use anyhow::{Context, Result};
use clap::Parser;
use image::{GenericImage, ImageBuffer, Rgba};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the input video file (mp4)
    #[arg(short, long)]
    input: PathBuf,

    /// Directory to save output frames and sprite sheet
    #[arg(short, long, default_value = "output")]
    output_dir: PathBuf,

    /// Generate a sprite sheet from the extracted frames
    #[arg(long, default_value_t = true)] // Default to true as per "then also... make into sprite sheet"
    sprite: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    println!("Input video: {:?}", args.input);
    println!("Output directory: {:?}", args.output_dir);

    // Create output directory if it doesn't exist
    if !args.output_dir.exists() {
        fs::create_dir_all(&args.output_dir)
            .context("Failed to create output directory")?;
    }

    // 1. Extract frames
    println!("Extracting frames...");
    extract_frames(&args.input, &args.output_dir)?;
    println!("Frames extracted successfully.");

    // 2. Generate sprite sheet (optional)
    if args.sprite {
        println!("Generating sprite sheet...");
        let sprite_path = args.output_dir.join("sprite.png");
        generate_spritesheet(&args.output_dir, &sprite_path)?;
        println!("Sprite sheet saved to {:?}", sprite_path);
    }

    Ok(())
}

fn extract_frames(input_path: &Path, output_dir: &Path) -> Result<()> {
    // ffmpeg -i input.mp4 -vf fps=4 output_dir/frame_%04d.png

    let output_pattern = output_dir.join("frame_%04d.png");

    println!("Running ffmpeg...");
    let status = Command::new("ffmpeg")
        .arg("-i")
        .arg(input_path)
        .arg("-vf")
        .arg("fps=4")
        .arg(output_pattern)
        .status()
        .context("Failed to execute ffmpeg. Make sure ffmpeg is installed and in your PATH.")?;

    if !status.success() {
        anyhow::bail!("ffmpeg command failed with status: {}", status);
    }

    Ok(())
}

fn generate_spritesheet(input_dir: &Path, output_file: &Path) -> Result<()> {
    // 1. Find all png files
    let mut files: Vec<PathBuf> = fs::read_dir(input_dir)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                filename.starts_with("frame_") &&
                path.extension()
                    .map(|ext| ext.to_string_lossy().to_lowercase() == "png")
                    .unwrap_or(false)
            } else {
                false
            }
        })
        .collect();

    if files.is_empty() {
        println!("No PNG files found in {:?}. Skipping sprite sheet generation.", input_dir);
        return Ok(());
    }

    // Sort files to ensure order (frame_0001, frame_0002, etc.)
    files.sort();

    let total_images = files.len();
    println!("Found {} images.", total_images);

    // 2. Load the first image to get dimensions
    let first_img = image::open(&files[0]).context("Failed to open first image")?;
    let (width, height) = (first_img.width(), first_img.height());

    // 3. Calculate layout
    // Target: Roughly square, max 12 rows.
    // Let R = rows, C = cols.
    // Ideal square: R ~= sqrt(N), C ~= sqrt(N).
    // Constraint: R <= 12.

    let ideal_rows = (total_images as f64).sqrt().ceil() as u32;
    let rows = std::cmp::min(ideal_rows, 12);
    let cols = (total_images as f64 / rows as f64).ceil() as u32;

    println!("Sprite sheet layout: {} columns x {} rows", cols, rows);

    let sprite_width = cols * width;
    let sprite_height = rows * height;

    let mut sprite_buffer: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::new(sprite_width, sprite_height);

    for (i, file_path) in files.iter().enumerate() {
        let img = image::open(file_path).context(format!("Failed to open image {:?}", file_path))?;

        // Ensure image dimensions match
        if img.width() != width || img.height() != height {
             println!("Warning: Image {:?} has different dimensions ({}x{}). Resizing to {}x{}.",
                file_path, img.width(), img.height(), width, height);
             // In a real app we might resize here, but for now we'll just try to paste or resize
             // Let's resize to fit the grid cell
             let resized = img.resize_exact(width, height, image::imageops::FilterType::Lanczos3);

             let row = (i as u32) / cols;
             let col = (i as u32) % cols;
             let x = col * width;
             let y = row * height;

             sprite_buffer.copy_from(&resized, x, y).context("Failed to copy image to sprite buffer")?;
        } else {
            let row = (i as u32) / cols;
            let col = (i as u32) % cols;
            let x = col * width;
            let y = row * height;

            sprite_buffer.copy_from(&img, x, y).context("Failed to copy image to sprite buffer")?;
        }
    }

    // 4. Save sprite sheet
    sprite_buffer.save(output_file).context("Failed to save sprite sheet")?;

    Ok(())
}
