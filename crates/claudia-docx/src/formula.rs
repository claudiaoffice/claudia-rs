//! Formulas as a line of words. A fraction, a power or a root stands in a formula's structure and not in its characters: read
//! one after the other, `1/2` would be `12`.

use claudia_office_package::{Error, OpenElement, XmlChild, XmlReader};
use claudia_ooxml::namespaces::M;

use crate::FoundInside;
use crate::inside::find;

/// Finds the words in `element`, if it is a part of a formula whose place in it says something, and gives it back if not.
pub(crate) fn find_in_formula(
    element: OpenElement,
    xml: &mut XmlReader<'_>,
    found: &mut Vec<FoundInside>,
) -> Result<Option<OpenElement>, Error> {
    let local = if element.name.is(&M, &element.name.local) {
        element.name.local.as_str()
    } else {
        ""
    };
    match local {
        "num" => find_part("", &element, xml, found)?,
        "den" => find_part("/", &element, xml, found)?,
        "sup" => find_part("^", &element, xml, found)?,
        "sub" => find_part("_", &element, xml, found)?,
        "rad" => find_root(&element, xml, found)?,
        "d" => find_in_brackets(&element, xml, found)?,
        "nary" => find_sum(&element, xml, found)?,
        _ => return Ok(Some(element)),
    }
    Ok(None)
}

/// A part after `sign`, in brackets unless it is a single number or character. An empty one is nothing.
fn find_part(
    sign: &str,
    element: &OpenElement,
    xml: &mut XmlReader<'_>,
    found: &mut Vec<FoundInside>,
) -> Result<(), Error> {
    let mut part = Vec::new();
    while let Some(child) = xml.next_child(element)? {
        if let XmlChild::Element(child) = child {
            find(child, xml, &mut part)?;
        }
    }
    if part.is_empty() {
        return Ok(());
    }
    let needs_brackets = !is_single(&part);
    say(sign, found);
    say(if needs_brackets { "(" } else { "" }, found);
    found.append(&mut part);
    say(if needs_brackets { ")" } else { "" }, found);
    Ok(())
}

fn find_root(element: &OpenElement, xml: &mut XmlReader<'_>, found: &mut Vec<FoundInside>) -> Result<(), Error> {
    while let Some(child) = xml.next_child(element)? {
        match child {
            XmlChild::Element(child) if child.name.is(&M, "deg") => find_part("", &child, xml, found)?,
            XmlChild::Element(child) if child.name.is(&M, "e") => find_part("√", &child, xml, found)?,
            XmlChild::Element(child) => find(child, xml, found)?,
            XmlChild::Text(_) => {}
        }
    }
    Ok(())
}

fn find_in_brackets(element: &OpenElement, xml: &mut XmlReader<'_>, found: &mut Vec<FoundInside>) -> Result<(), Error> {
    let [mut begin, mut between, mut end] = ["(", "|", ")"].map(str::to_owned);
    let mut is_first = true;
    while let Some(child) = xml.next_child(element)? {
        match child {
            XmlChild::Element(child) if child.name.is(&M, "dPr") => {
                for (name, sign) in signs(&child, xml)? {
                    match name.as_str() {
                        "begChr" => begin = sign,
                        "sepChr" => between = sign,
                        "endChr" => end = sign,
                        _ => {}
                    }
                }
            }
            XmlChild::Element(child) => {
                say(if is_first { &begin } else { &between }, found);
                is_first = false;
                find(child, xml, found)?;
            }
            XmlChild::Text(_) => {}
        }
    }
    say(&end, found);
    Ok(())
}

/// A sum, an integral or the like, whose sign is a property.
fn find_sum(element: &OpenElement, xml: &mut XmlReader<'_>, found: &mut Vec<FoundInside>) -> Result<(), Error> {
    let mut sign = Some("∫".to_owned());
    while let Some(child) = xml.next_child(element)? {
        match child {
            XmlChild::Element(child) if child.name.is(&M, "naryPr") => {
                let own = signs(&child, xml)?.into_iter().find(|(name, _)| name == "chr");
                sign = own.map(|(_, own)| own).or(sign);
            }
            XmlChild::Element(child) => {
                say(&sign.take().unwrap_or_default(), found);
                find(child, xml, found)?;
            }
            XmlChild::Text(_) => {}
        }
    }
    Ok(())
}

/// The properties that have a value, by name.
fn signs(properties: &OpenElement, xml: &mut XmlReader<'_>) -> Result<Vec<(String, String)>, Error> {
    let mut signs = Vec::new();
    while let Some(child) = xml.next_child(properties)? {
        if let XmlChild::Element(child) = child {
            let value = child.attributes.iter().find(|attribute| attribute.name.is(&M, "val"));
            signs.extend(value.map(|value| (child.name.local.clone(), value.value.clone())));
            xml.capture(child)?;
        }
    }
    Ok(signs)
}

fn is_single(part: &[FoundInside]) -> bool {
    let mut words = String::new();
    for found in part {
        match found {
            FoundInside::Words(more) => words.push_str(more),
            _ => return false,
        }
    }
    words.chars().count() == 1 || words.chars().all(char::is_numeric)
}

fn say(sign: &str, found: &mut Vec<FoundInside>) {
    if !sign.is_empty() {
        found.push(FoundInside::Words(sign.to_owned()));
    }
}
