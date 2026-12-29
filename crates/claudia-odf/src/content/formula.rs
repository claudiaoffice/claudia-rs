//! Formulas as a line of words. A fraction, a power or a root stands in a formula's structure and not in its characters:
//! read one after the other, `1/2` would be `12`.

use claudia_office_package::{Error, OpenElement, XmlChild, XmlReader};

use crate::namespaces::MATH;

/// The formula `math`, whose start was just read, as a line: `(a+b)/2`, `x^2`, `√2`. It is empty when there is nothing to
/// read in it.
pub(crate) fn formula_line(math: &OpenElement, xml: &mut XmlReader<'_>) -> Result<String, Error> {
    Ok(parts(math, xml)?.concat())
}

/// What each child element of `parent` reads.
fn parts(parent: &OpenElement, xml: &mut XmlReader<'_>) -> Result<Vec<String>, Error> {
    let mut parts = Vec::new();
    while let Some(child) = xml.next_child(parent)? {
        if let XmlChild::Element(child) = child {
            parts.push(line_of(&child, xml)?);
        }
    }
    Ok(parts)
}

fn line_of(element: &OpenElement, xml: &mut XmlReader<'_>) -> Result<String, Error> {
    let local = if element.name.is(&MATH, &element.name.local) {
        element.name.local.as_str()
    } else {
        ""
    };
    match local {
        "mi" | "mn" | "mo" | "mtext" | "ms" => return words(element, xml),
        "mfenced" => return fenced(element, xml),
        _ => {}
    }
    let parts = parts(element, xml)?;
    let part = |index: usize| parts.get(index).map_or("", String::as_str);
    Ok(match local {
        // The same formula in the words of a program that made it, and sizes.
        "annotation" | "annotation-xml" | "mspace" | "none" => String::new(),
        "mfrac" => format!("{}/{}", in_brackets(part(0)), in_brackets(part(1))),
        "msqrt" => format!("√{}", in_brackets(&parts.concat())),
        "mroot" => format!("{}√{}", in_brackets(part(1)), in_brackets(part(0))),
        "msup" | "mover" => format!("{}{}", part(0), after("^", part(1))),
        "msub" | "munder" => format!("{}{}", part(0), after("_", part(1))),
        "msubsup" | "munderover" => format!("{}{}{}", part(0), after("_", part(1)), after("^", part(2))),
        "mtr" | "mlabeledtr" => parts.join(" "),
        "mtable" => parts.join("; "),
        _ => parts.concat(),
    })
}

fn words(element: &OpenElement, xml: &mut XmlReader<'_>) -> Result<String, Error> {
    let mut words = String::new();
    while let Some(child) = xml.next_child(element)? {
        match child {
            XmlChild::Text(text) => words.push_str(&text),
            XmlChild::Element(child) => words.push_str(&line_of(&child, xml)?),
        }
    }
    Ok(words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Parts in brackets that are attributes.
fn fenced(element: &OpenElement, xml: &mut XmlReader<'_>) -> Result<String, Error> {
    let sign = |name: &str, otherwise: &str| {
        let own = element.attributes.iter().find(|attribute| attribute.name.local == name);
        own.map_or_else(|| otherwise.to_owned(), |own| own.value.trim().to_owned())
    };
    let (open, between, close) = (sign("open", "("), sign("separators", ","), sign("close", ")"));
    let between = between.chars().next().map_or_default(String::from);
    Ok(format!("{open}{}{close}", parts(element, xml)?.join(&between)))
}

/// `part` after `sign`; nothing when there is none.
fn after(sign: &str, part: &str) -> String {
    if part.is_empty() {
        String::new()
    } else {
        format!("{sign}{}", in_brackets(part))
    }
}

/// `part` in brackets, unless it is a single character or a number.
fn in_brackets(part: &str) -> String {
    if part.chars().nth(1).is_none() || part.chars().all(char::is_numeric) {
        part.to_owned()
    } else {
        format!("({part})")
    }
}
