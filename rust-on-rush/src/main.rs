//! `rush` — command line entry point.

use clap::{Parser, Subcommand};
use rush::site::Site;
use rush::{scaffold, server, Result};

#[derive(Parser)]
#[command(
    name = "rush",
    version,
    about = "Rust on Rush — websites built with convention over configuration",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new site with a working example
    Init {
        /// Directory name of the new site
        name: String,
        /// Write into a non-empty directory
        #[arg(long)]
        force: bool,
    },
    /// Create a controller, a view and a route (alias: g)
    #[command(alias = "g")]
    Generate {
        #[command(subcommand)]
        target: Generate,
    },
    /// Start the development server
    Serve {
        /// Port on 127.0.0.1
        #[arg(short, long, default_value_t = 4000)]
        port: u16,
        /// Simulate a subpath, for example /my-repo
        #[arg(long, value_name = "PATH")]
        base_url: Option<String>,
    },
    /// Build the static site into dist/
    Build {
        /// Override base_url from config/routes.toml, for example /my-repo
        #[arg(long, value_name = "PATH")]
        base_url: Option<String>,
    },
}

#[derive(Subcommand)]
enum Generate {
    /// controller + view + [[routes]] entry
    Page {
        name: String,
        #[arg(long)]
        force: bool,
    },
    /// model + content directory + index and show views + routes
    Collection {
        name: String,
        #[arg(long)]
        force: bool,
    },
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        Command::Init { name, force } => {
            let files = scaffold::init(&cwd, &name, force)?;
            println!("Created site `{name}` with {} files:", files.len());
            for file in &files {
                println!("  {name}/{file}");
            }
            println!();
            println!("Next steps:");
            println!("  cd {name}");
            println!("  rush serve          # http://127.0.0.1:4000");
            println!("  rush build          # static site in dist/");
        }
        Command::Generate { target } => match target {
            Generate::Page { name, force } => {
                let files = scaffold::generate_page(&cwd, &name, force)?;
                println!("Generated page `/{name}`:");
                for file in files {
                    println!("  {file}");
                }
            }
            Generate::Collection { name, force } => {
                let files = scaffold::generate_collection(&cwd, &name, force)?;
                println!("Generated collection `{name}` (routes /{name} and /{name}/:slug):");
                for file in files {
                    println!("  {file}");
                }
            }
        },
        Command::Serve { port, base_url } => {
            server::serve(&cwd, port, base_url.as_deref())?;
        }
        Command::Build { base_url } => {
            let site = Site::load(&cwd)?;
            let report = site.build(base_url.as_deref())?;
            for warning in &report.warnings {
                eprintln!("warning: {warning}");
            }
            println!(
                "Built {} HTML pages into dist/ (base_url = {})",
                report.pages(),
                report.base_url
            );
            for file in &report.files {
                println!("  dist/{file}");
            }
            println!();
            println!("Upload `dist/` to any static host, or push to run CI.");
        }
    }
    Ok(())
}
