import sharp from "sharp";
import { readFileSync } from "node:fs";
const mark = readFileSync("public/brand/mark.svg");
for (const size of [16, 32, 180, 192, 512])
  await sharp(mark)
    .resize(size)
    .png()
    .toFile("public/brand/" + size + ".png");
await sharp(
  Buffer.from(
    '<svg width="1200" height="630"><rect width="1200" height="630" fill="#f6efe6"/><text x="120" y="330" font-size="135" font-family="Georgia" fill="#28211d">DropQueue</text><text x="125" y="425" font-size="42" fill="#a64025">Fair admission, one ticket at a time.</text></svg>',
  ),
)
  .composite([
    {
      input: await sharp(mark).resize(220).png().toBuffer(),
      top: 185,
      left: 865,
    },
  ])
  .png()
  .toFile("public/brand/share.png");
