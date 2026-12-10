"""Read the badge in an Explorer icon crop, including Windows' DPI scaling."""
import time

from PIL import Image, ImageChops, ImageDraw, ImageGrab


GLYPHS = {
    "1": ("010", "110", "010", "010", "111"),
    "9": ("111", "101", "111", "001", "111"),
    "+": ("000", "010", "111", "010", "000"),
    "plain": ("000",) * 5,
}


def glyph(image, left, top, cell):
    # Positions are relative to the 24-unit blue field in the original badge.
    def ink(column, row):
        x = int((left + (column + .5) * cell) * image.width / 24)
        y = int((top + (row + .5) * cell) * image.height / 24)
        return "1" if image.getpixel((x, y))[1] < 100 else "0"
    return tuple("".join(ink(x, y) for x in range(3)) for y in range(5))


def matches(image, count):
    if count > 9:
        return glyph(image, 1, 4, 3) == GLYPHS["9"] and glyph(image, 13, 4, 3) == GLYPHS["+"]
    return glyph(image, 6, 2, 4) == GLYPHS[str(count) if count else "plain"]


def capture_badge(bounds, count):
    deadline = time.monotonic() + 4
    while time.monotonic() < deadline:
        button = ImageGrab.grab(bbox=tuple(bounds), all_screens=True).convert("RGB")
        r, g, b = button.split()
        blue = ImageChops.subtract(b, r).point(lambda v: 255 if v > 70 else 0)
        green = ImageChops.subtract(g, r).point(lambda v: 255 if v > 45 else 0)
        blue_field = ImageChops.multiply(blue, green).getbbox()
        if blue_field:
            icon = button.crop(blue_field)
            if min(icon.size) >= 8 and matches(icon, count):
                return icon
        time.sleep(.08)
    raise AssertionError(f"Explorer did not paint the expected badge for {count} unread events")


def gallery(images, destination):
    sheet = Image.new("RGB", (len(images) * 110, 115), "white")
    draw = ImageDraw.Draw(sheet)
    for index, (label, icon) in enumerate(images.items()):
        sheet.paste(icon.resize((72, 72), Image.Resampling.NEAREST), (index * 110 + 19, 10))
        draw.text((index * 110 + 12, 91), label, fill="black")
    sheet.save(destination)
