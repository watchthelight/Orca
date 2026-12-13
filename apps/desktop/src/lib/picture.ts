// <wtl> project: orca | file: apps/desktop/src/lib/picture.ts | author: watchthelight </wtl>
// Makes the small picture a listener keeps and sends to the other side of a Pod: a square WebP,
// 96 pixels wide, cut from the middle of the account picture, under the protocol's 32 KiB.

/** The side of the kept picture, in pixels. */
export const PICTURE_SIZE = 96;
/** The most a picture may weigh, as the protocol says. */
export const MAX_PICTURE_BYTES = 32 * 1024;

/** Shrinks any picture the browser can read into the WebP Orca keeps. */
export async function shrink(original: ArrayBuffer): Promise<Uint8Array> {
  const bitmap = await createImageBitmap(new Blob([original]));
  try {
    const side = Math.min(bitmap.width, bitmap.height);
    const canvas = document.createElement("canvas");
    canvas.width = PICTURE_SIZE;
    canvas.height = PICTURE_SIZE;
    const context = canvas.getContext("2d");
    if (context === null) throw new Error("no drawing context");
    context.imageSmoothingQuality = "high";
    context.drawImage(
      bitmap,
      (bitmap.width - side) / 2,
      (bitmap.height - side) / 2,
      side,
      side,
      0,
      0,
      PICTURE_SIZE,
      PICTURE_SIZE,
    );
    for (const quality of [0.86, 0.7, 0.5]) {
      const blob = await new Promise<Blob | null>((done) =>
        canvas.toBlob(done, "image/webp", quality),
      );
      if (blob === null || blob.type !== "image/webp") throw new Error("WebP is not available");
      if (blob.size <= MAX_PICTURE_BYTES) return new Uint8Array(await blob.arrayBuffer());
    }
    throw new Error("the picture stays too large");
  } finally {
    bitmap.close();
  }
}

/** An image address for kept WebP bytes. */
export function pictureAddress(bytes: Uint8Array): string {
  let text = "";
  for (const byte of bytes) text += String.fromCharCode(byte);
  return `data:image/webp;base64,${btoa(text)}`;
}
