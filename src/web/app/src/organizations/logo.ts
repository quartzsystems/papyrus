// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/** The largest side of a stored logo, in image pixels. */
export const LOGO_SIZE = 256;
/** The largest file accepted before shrinking. */
export const MAX_LOGO_FILE_BYTES = 10 * 1024 * 1024;
export const LOGO_TYPES = [
  "image/png",
  "image/jpeg",
  "image/webp",
  "image/gif",
  "image/svg+xml",
];

/**
 * Draws an image file at most `size` (LOGO_SIZE unless given) on its longer side and returns it as a
 * PNG: small enough to store, and never an SVG (which can carry script).
 */
export async function prepareLogo(file: File, size = LOGO_SIZE): Promise<Blob> {
  if (!LOGO_TYPES.includes(file.type)) {
    throw new Error("Choose a PNG, JPEG, WebP, GIF or SVG image.");
  }
  if (file.size > MAX_LOGO_FILE_BYTES) {
    throw new Error("Choose an image of at most 10 MB.");
  }
  const url = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const width = image.naturalWidth || size;
    const height = image.naturalHeight || size;
    const scale = Math.min(1, size / Math.max(width, height));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(width * scale));
    canvas.height = Math.max(1, Math.round(height * scale));
    const context = canvas.getContext("2d");
    if (context === null) throw new Error("This browser cannot read images.");
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    return await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((blob) => {
        if (blob === null) reject(new Error("The image could not be read."));
        else resolve(blob);
      }, "image/png");
    });
  } catch (e) {
    throw e instanceof Error && e.message.startsWith("Choose")
      ? e
      : new Error("The image could not be read. Try another file.");
  } finally {
    URL.revokeObjectURL(url);
  }
}
