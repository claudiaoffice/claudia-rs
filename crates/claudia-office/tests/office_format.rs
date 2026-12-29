//! The trait [`OfficeFormat`], tried on two made-up formats that are nothing like a text of one piece: a workbook of many
//! sheets with many rows, and slides with pictures.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_office::{
    FileFormat, Loss, LossEffect, LossKind, LossReport, NextPiece, OfficeFile, OfficeFileKind, OfficeFormat,
    PieceReader, PieceWriter, ReadError, WriteError,
};
use claudia_office_package::{Error, Limit, ReadLimits, StopSignal};

/// A workbook as lines: `# name` begins a sheet, `!` is a comment, which no piece holds, any other line is a row.
struct LineWorkbook;

#[derive(Debug, Clone, PartialEq)]
enum WorkbookPiece {
    Sheet(String),
    Row(Vec<String>),
}

struct LineReader<'f> {
    lines: std::str::Lines<'f>,
    stop: StopSignal,
    report: LossReport,
}

impl PieceReader for LineReader<'_> {
    type Piece = WorkbookPiece;

    fn next_piece(mut self) -> Result<NextPiece<Self>, ReadError> {
        self.stop.check()?;
        while let Some(line) = self.lines.next() {
            if line.starts_with('!') {
                self.report.add(Loss::new(LossKind::Comment, LossEffect::Gone));
                continue;
            }
            let piece = match line.strip_prefix("# ") {
                Some(name) => WorkbookPiece::Sheet(name.to_owned()),
                None => WorkbookPiece::Row(line.split(',').map(str::to_owned).collect()),
            };
            return Ok(NextPiece::Piece(piece, self));
        }
        Ok(NextPiece::End(self.report))
    }
}

struct LineWriter {
    bytes: Vec<u8>,
    stop: StopSignal,
}

impl PieceWriter for LineWriter {
    type Piece = WorkbookPiece;

    fn write_piece(&mut self, piece: WorkbookPiece) -> Result<(), WriteError> {
        self.stop.check()?;
        let line = match piece {
            WorkbookPiece::Sheet(name) => format!("# {name}\n"),
            WorkbookPiece::Row(cells) => format!("{}\n", cells.join(",")),
        };
        self.bytes.extend(line.into_bytes());
        Ok(())
    }

    fn finish(self) -> Result<OfficeFile, WriteError> {
        let report = LossReport::default();
        Ok(OfficeFile {
            bytes: self.bytes,
            report,
        })
    }
}

/// Writes `pieces` as the format `F`.
fn written<F: OfficeFormat>(
    pieces: impl IntoIterator<Item = F::Piece>,
    stop: StopSignal,
) -> Result<OfficeFile, WriteError> {
    let mut writer = F::write(stop)?;
    for piece in pieces {
        writer.write_piece(piece)?;
    }
    writer.finish()
}

impl OfficeFormat for LineWorkbook {
    const FILE_FORMAT: FileFormat = FileFormat::Docx;
    type Piece = WorkbookPiece;
    type Reader<'f> = LineReader<'f>;
    type Writer = LineWriter;

    fn read(bytes: &[u8], limits: ReadLimits) -> Result<LineReader<'_>, ReadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ReadError::NotThisFormat)?;
        Ok(LineReader {
            lines: text.lines(),
            stop: limits.stop,
            report: LossReport::default(),
        })
    }

    fn write(stop: StopSignal) -> Result<LineWriter, WriteError> {
        let bytes = Vec::new();
        Ok(LineWriter { bytes, stop })
    }
}

/// `sheets` sheets of `rows` rows each, made one after the other; `made` counts them.
fn workbook(sheets: usize, rows: usize, made: &Rc<Cell<usize>>) -> impl Iterator<Item = WorkbookPiece> + use<> {
    let made = Rc::clone(made);
    let sheet = move |sheet: usize| {
        let of_sheet = (0..rows).map(move |row| WorkbookPiece::Row(vec![sheet.to_string(), row.to_string()]));
        std::iter::once(WorkbookPiece::Sheet(format!("Sheet {sheet}"))).chain(of_sheet)
    };
    (0..sheets).flat_map(sheet).inspect(move |_| made.set(made.get() + 1))
}

#[test]
fn a_workbook_goes_through_one_row_at_a_time() {
    let made = Rc::new(Cell::new(0));
    let file = written::<LineWorkbook>(workbook(20, 500, &made), StopSignal::never()).unwrap();
    assert!(file.report.is_empty());

    let mut expected = workbook(20, 500, &made);
    let mut reader = LineWorkbook::read(&file.bytes, ReadLimits::default()).unwrap();
    let mut read = 0;
    let report = loop {
        match reader.next_piece().unwrap() {
            NextPiece::Piece(piece, rest) => {
                assert_eq!(Some(piece), expected.next());
                read += 1;
                reader = rest;
            }
            NextPiece::End(report) => break report,
        }
    };
    assert_eq!((read, expected.next()), (20 * 501, None));
    assert!(report.is_empty());
}

#[test]
fn the_end_of_a_file_brings_what_was_lost_on_the_way() {
    let reader = LineWorkbook::read(b"# Food\n!why?\nbread,2\n!really?\n", ReadLimits::default()).unwrap();
    let mut pieces = Vec::new();
    let report = reader.read_all(|piece| pieces.push(piece)).unwrap();
    assert_eq!(pieces.len(), 2);
    let lost: Vec<_> = report.losses().map(|loss| (loss.kind(), loss.count().get())).collect();
    assert_eq!(lost, [(LossKind::Comment, 2)]);
}

/// Says to stop when it was asked `times` times.
fn stop_after(times: usize) -> StopSignal {
    let asked = AtomicUsize::new(0);
    StopSignal::new(move || asked.fetch_add(1, Ordering::Relaxed) >= times)
}

#[test]
fn reading_and_writing_stop_between_two_pieces() {
    let made = Rc::new(Cell::new(0));
    let stopped = written::<LineWorkbook>(workbook(1000, 1000, &made), stop_after(10));
    assert_eq!(stopped.map(|file| file.bytes), Err(WriteError::Stopped));
    assert_eq!(made.get(), 11, "nothing more was asked of the document");

    let limits = ReadLimits {
        stop: stop_after(1),
        ..ReadLimits::default()
    };
    let mut pieces = 0;
    let read = LineWorkbook::read(b"a\nb\nc", limits)
        .unwrap()
        .read_all(|_| pieces += 1);
    assert_eq!((read, pieces), (Err(ReadError::Stopped), 1));
}

/// Slides as lines: `slide` with the names of its pictures. The bytes of the pictures follow each on their own.
struct LineSlides;

#[derive(Debug, Clone, PartialEq)]
enum SlidesPiece {
    /// A slide with the handles of its pictures.
    Slide(Vec<usize>),
    /// The bytes behind a handle, once, however many slides show it.
    Picture(usize, Vec<u8>),
}

struct SlidesReader(std::vec::IntoIter<SlidesPiece>);

impl PieceReader for SlidesReader {
    type Piece = SlidesPiece;

    fn next_piece(mut self) -> Result<NextPiece<Self>, ReadError> {
        Ok(match self.0.next() {
            Some(piece) => NextPiece::Piece(piece, self),
            None => NextPiece::End(LossReport::default()),
        })
    }
}

#[derive(Default)]
struct SlidesWriter(Vec<u8>);

impl PieceWriter for SlidesWriter {
    type Piece = SlidesPiece;

    fn write_piece(&mut self, piece: SlidesPiece) -> Result<(), WriteError> {
        match piece {
            SlidesPiece::Slide(shown) => {
                let handles: String = shown.iter().map(usize::to_string).collect();
                self.0.extend(format!("s{handles}\n").into_bytes());
            }
            SlidesPiece::Picture(handle, picture) => {
                self.0.extend(format!("p{handle}").into_bytes());
                self.0.extend(picture);
                self.0.push(b'\n');
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<OfficeFile, WriteError> {
        let report = LossReport::from_iter([Loss::new(LossKind::Macro, LossEffect::Gone)]);
        Ok(OfficeFile { bytes: self.0, report })
    }
}

impl OfficeFormat for LineSlides {
    const FILE_FORMAT: FileFormat = FileFormat::Odt;
    type Piece = SlidesPiece;
    type Reader<'f> = SlidesReader;
    type Writer = SlidesWriter;

    fn read(bytes: &[u8], _: ReadLimits) -> Result<SlidesReader, ReadError> {
        let mut pieces = Vec::new();
        for line in bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
            let handle = |byte: &u8| usize::from(byte - b'0');
            pieces.push(match line.split_first() {
                Some((b's', shown)) => SlidesPiece::Slide(shown.iter().map(handle).collect()),
                Some((b'p', [name, bytes @ ..])) => SlidesPiece::Picture(handle(name), bytes.to_vec()),
                _ => return Err(ReadError::Damaged),
            });
        }
        Ok(SlidesReader(pieces.into_iter()))
    }

    fn write(_: StopSignal) -> Result<SlidesWriter, WriteError> {
        Ok(SlidesWriter::default())
    }
}

#[test]
fn a_picture_travels_as_a_handle_with_its_bytes_beside_it() {
    let slides = vec![
        SlidesPiece::Slide(vec![1, 2]),
        SlidesPiece::Picture(1, b"cat".to_vec()),
        SlidesPiece::Picture(2, b"dog".to_vec()),
        SlidesPiece::Slide(vec![1]),
    ];
    let file = written::<LineSlides>(slides.clone(), StopSignal::never()).unwrap();
    assert_eq!(file.report.losses().count(), 1, "a file comes with its report");
    let mut read = Vec::new();
    let reader = LineSlides::read(&file.bytes, ReadLimits::default()).unwrap();
    reader.read_all(|piece| read.push(piece)).unwrap();
    assert_eq!(read, slides);
}

#[test]
fn a_person_learns_which_of_five_things_is_wrong_with_a_file() {
    let damaged = Error::Damaged {
        part: None,
        reason: "cut".to_owned(),
    };
    let said = [
        (Error::NotAPackage, ReadError::NotThisFormat),
        (damaged, ReadError::Damaged),
        (Error::PasswordProtected, ReadError::PasswordProtected),
        (Error::TooLarge(Limit::Ratio), ReadError::TooLarge),
        (Error::TooLarge(Limit::Depth), ReadError::TooLarge),
        (Error::Stopped, ReadError::Stopped),
        (Error::NoSuchPart("a".to_owned()), ReadError::Damaged),
        (Error::CannotWrite("a".to_owned()), ReadError::Damaged),
        (Error::OutOfOrder("a"), ReadError::Damaged),
    ];
    for (error, read_error) in said {
        assert_eq!(ReadError::from(error.clone()), read_error, "{error}");
        let write_error = if error == Error::Stopped {
            WriteError::Stopped
        } else {
            WriteError::CannotWrite
        };
        assert_eq!(WriteError::from(error), write_error);
    }
}

#[test]
fn errors_say_what_happened_without_a_word_of_the_file() {
    assert_eq!(ReadError::TooLarge.to_string(), "the file is too large to import");
    assert_eq!(ReadError::NotThisFormat.to_string(), "the file is not of this format");
    assert_eq!(
        ReadError::PasswordProtected.to_string(),
        "the file is protected with a password"
    );
    assert_eq!(ReadError::Damaged.to_string(), "the file is damaged");
    let other = [
        (OfficeFileKind::Text, "a text"),
        (OfficeFileKind::Spreadsheet, "a spreadsheet"),
        (OfficeFileKind::Presentation, "a presentation"),
        (OfficeFileKind::Other, "something else"),
    ];
    for (kind, said) in other {
        assert_eq!(
            ReadError::OtherKind(kind).to_string(),
            format!("the file is of another kind: {said}")
        );
        assert_eq!(
            ReadError::SingleXmlFile(kind).to_string(),
            format!("the file is saved as a single XML file: {said}")
        );
    }
    assert_eq!(ReadError::Stopped.to_string(), "reading was stopped");
    assert_eq!(WriteError::Stopped.to_string(), "writing was stopped");
    assert_eq!(WriteError::CannotWrite.to_string(), "the file could not be written");
}

#[test]
fn a_file_keeps_its_document_out_of_the_logs() {
    let file = OfficeFile {
        bytes: b"Salary".to_vec(),
        report: LossReport::default(),
    };
    let said = format!("{file:?}");
    assert!(said.contains("size: 6"), "{said}");
    assert!(!said.contains("83") && !said.contains("Salary"), "{said}");
}
