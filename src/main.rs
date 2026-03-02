use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter};
use byteorder::BigEndian;

use std::path::PathBuf;
use clap::{Parser, ArgGroup, Subcommand, CommandFactory, error::ErrorKind};

use cwlib_rs::io::serdes::{Deserializer};
use cwlib_rs::types::farc::{FileArchive};
use cwlib_rs::types::filedb::{FileDB};

#[derive(Parser, Debug)]
#[command(
    group(
        ArgGroup::new("identifier")
            .args(&["path", "hash", "guid"])
            .required(true)
            .multiple(false)
    )
)]
struct IdentifierArgs {
    #[arg(long = "path", short = 'p')]
    path: Option<String>,

    #[arg(long = "hash", short = 's')]
    hash: Option<String>,

    #[arg(long = "guid", short = 'g')]
    guid: Option<u32>,
}

#[derive(Subcommand, Debug)]
enum Mode {
    Extract {
        #[command(flatten)]
        identifier: IdentifierArgs,

        #[arg(long = "farc-path", short = 'f')]
        farc_path: PathBuf,

        #[arg(long = "file-db-path", short = 'd')]
        file_db_path: Option<PathBuf>,

        #[arg(long = "output-path", short = 'o')]
        output_path: PathBuf,
    },
    Insert,
    Create,
}

#[derive(Parser, Debug)]
#[command(
    version,
    about,
    long_about = None,
)]
struct Args {
    #[command(subcommand)]
    mode: Mode,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    println!("{:#?}", args);

    match args.mode {
        Mode::Extract {
            identifier,
            farc_path,
            file_db_path,
            output_path,
        } => {
            let file = File::open(&farc_path)?;
            let mut farc_reader = BufReader::new(file);
            let farc = FileArchive::deserialize_from::<_, BigEndian>(&mut farc_reader)?;

            let file_db = if identifier.path.is_some() || identifier.guid.is_some() {
                // Handle some arg preprocessor stuff here
                let path = file_db_path.as_ref().unwrap_or_else(|| {
                    Args::command().error(
                        ErrorKind::MissingRequiredArgument,
                        "--file-db-path is required with --path or --guid is used",
                    ).exit()
                });

                let file = File::open(path)?;
                let mut file_db_reader = BufReader::new(file);
                Some(FileDB::deserialize_from::<_, BigEndian>(&mut file_db_reader)?)
            } else {
                None
            };

            let entry = if let Some(ref hash_str) = identifier.hash {
                let mut hash_bytes = [0u8; 20];
                hex::decode_to_slice(hash_str, &mut hash_bytes)?;
                farc.get_entry_by_hash(&hash_bytes).unwrap()
            } else if let Some(path) = identifier.path {
                let file_db_ref = file_db.as_ref().unwrap();
                let db_entry = file_db_ref.get_entry_by_path(path).unwrap();
                farc.get_entry_by_hash(&db_entry.hash).unwrap()
            } else if let Some(guid) = identifier.guid {
                let file_db_ref = file_db.as_ref().unwrap();
                let db_entry = file_db_ref.get_entry_by_guid(guid).unwrap();
                farc.get_entry_by_hash(&db_entry.hash).unwrap()
            } else {
                unreachable!("ArgGroup guarantees one identifier");
            };

            let out_file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(output_path)?;

            let mut writer = BufWriter::new(out_file);

            entry.get_file(&mut farc_reader, &mut writer)?;
        }

        Mode::Insert => {}

        Mode::Create => {}
    }

    Ok(())
}
