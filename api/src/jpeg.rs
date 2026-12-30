//! Reading the file of a picture, as far as that is needed to keep it.

/// A JPEG file with nothing in it but the picture.
#[derive(Debug, PartialEq)]
pub struct Jpeg {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Jpeg {
    /// Reads a file, or gives nothing if it is not a whole JPEG file. Leaves out everything that is
    /// not needed to show it, such as where and when a camera took it, and what follows after it.
    pub fn read(file: &[u8]) -> Option<Self> {
        let mut bytes = Vec::with_capacity(file.len());
        let mut rest = file.strip_prefix(&[0xff, 0xd8])?;
        bytes.extend([0xff, 0xd8]);
        let mut size = None;
        let mut is_drawn = false;
        loop {
            rest = rest.strip_prefix(&[0xff])?;
            // Any number of these can come before a part.
            while let Some(shorter) = rest.strip_prefix(&[0xff]) {
                rest = shorter;
            }
            let (&kind, after) = rest.split_first()?;
            if kind == 0xd9 {
                bytes.extend([0xff, 0xd9]);
                break;
            }
            // The length counts its own two bytes.
            let length = usize::from(u16::from_be_bytes(*after.first_chunk()?));
            let (part, after) = after.split_at_checked(length)?;
            let content = part.get(2..)?;
            rest = after;
            let is_needed = match kind {
                // Tables, and how often the decoder starts afresh.
                0xc4 | 0xcc | 0xdb | 0xdd => true,
                0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                    let &[_, a, b, c, d] = content.first_chunk()?;
                    let sides = [[a, b], [c, d]].map(|side| u32::from(u16::from_be_bytes(side)));
                    if size.replace(sides).is_some() {
                        return None;
                    }
                    true
                }
                0xda => {
                    is_drawn = true;
                    true
                }
                // How to read the colours. The first can also have a small copy of the picture.
                0xe0 => content.starts_with(b"JFIF\0") && content.len() == 14,
                0xe2 => content.starts_with(b"ICC_PROFILE\0"),
                0xee => content.starts_with(b"Adobe") && content.len() == 12,
                _ => false,
            };
            if is_needed {
                bytes.extend([0xff, kind]);
                bytes.extend(part);
            }
            if kind == 0xda {
                let end = end_of_drawing(rest)?;
                let (drawing, after) = rest.split_at(end);
                bytes.extend(drawing);
                rest = after;
            }
        }
        let [height, width] = size.filter(|_| is_drawn)?;
        (width > 0 && height > 0).then_some(Self {
            bytes,
            width,
            height,
        })
    }
}

/// Where the next part begins after the pixels.
fn end_of_drawing(bytes: &[u8]) -> Option<usize> {
    // In between the pixels, this byte is followed by a zero or by one of eight marks.
    bytes
        .windows(2)
        .position(|pair| pair[0] == 0xff && !matches!(pair[1], 0 | 0xd0..=0xd7 | 0xff))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(kind: u8, content: &[u8]) -> Vec<u8> {
        let length = u16::try_from(content.len() + 2).unwrap().to_be_bytes();
        [&[0xff, kind], &length[..], content].concat()
    }

    const START: &[u8] = &[0xff, 0xd8];
    const END: &[u8] = &[0xff, 0xd9];
    /// 3 pixels high and 258 wide.
    const FRAME: &[u8] = &[8, 0, 3, 1, 2, 1, 1, 0x11, 0];
    const PIXELS: &[u8] = &[1, 2, 0xff, 0, 3, 0xff, 0xd0, 4, 0xff, 0xd7, 5];

    fn plain() -> Vec<u8> {
        [
            START,
            &part(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"),
            &part(0xe2, b"ICC_PROFILE\0\x01\x01colours"),
            &part(0xdb, &[7; 65]),
            &part(0xc2, FRAME),
            &part(0xc4, &[1; 20]),
            &part(0xda, &[1, 1, 0, 0, 63, 0]),
            PIXELS,
            &part(0xc4, &[2; 20]),
            &part(0xda, &[1, 1, 0, 0, 63, 0]),
            PIXELS,
            END,
        ]
        .concat()
    }

    #[test]
    fn a_plain_file_stays_as_it_is() {
        let file = plain();
        let read = Jpeg::read(&file).unwrap();
        assert_eq!((read.width, read.height), (258, 3));
        assert_eq!(read.bytes, file);
    }

    #[test]
    fn what_a_camera_adds_is_left_out() {
        let extras = [
            part(0xe1, b"Exif\0\0where it was taken"),
            part(0xe0, b"JFXX\0\x10a small copy"),
            part(0xe2, b"MPF\0another picture"),
            part(0xed, b"Photoshop 3.0\0by whom"),
            part(0xfe, b"a comment"),
            // Allowed before any part.
            vec![0xff, 0xff],
        ]
        .concat();
        let file = plain();
        let with_extras = [START, &extras, &file[2..], b"a film"].concat();
        assert_eq!(Jpeg::read(&with_extras).unwrap().bytes, file);
    }

    #[test]
    fn anything_else_is_refused() {
        let file = plain();
        for length in 0..file.len() {
            assert_eq!(Jpeg::read(&file[..length]), None, "{length}");
        }
        assert_eq!(Jpeg::read(b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(Jpeg::read(b"<svg onload='alert(1)'/>"), None);
        assert_eq!(Jpeg::read(&[START, END].concat()), None);
        let empty = [
            START,
            &part(0xc0, &[8, 0, 0, 0, 0]),
            &part(0xda, &[]),
            PIXELS,
            END,
        ];
        assert_eq!(Jpeg::read(&empty.concat()), None);
        assert_eq!(
            Jpeg::read(&[START, &[0xff, 0xe1, 0, 0], END].concat()),
            None
        );
    }
}
