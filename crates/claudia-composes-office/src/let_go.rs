//! What a mapping leaves out on purpose, and why (D3242).

/// Why something of a file is neither in the text nor a loss of its own. The list is closed, so that each reason is thought
/// of once and can be read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LetGo {
    /// Its words are in the text, and it says nothing beside them.
    ItsWordsAreInTheText,
    /// It belongs to something that is in the report as one thing: the columns of a table, the size of a picture, the
    /// name of a form field.
    ReportedWithTheWhole,
    /// A tracked change took it out, and the report says that the text comes in as if all were accepted.
    TakenOutByAChange,
    /// It was asked whether the words look special, and that is what it is about.
    AskedForTheLook,
    /// The file has the same once more in another form, which came in.
    AnotherFormCameIn,
    /// Nobody sees it when the file is open: a bookmark, a revision's number, a style that no word has.
    NobodySeesIt,
    /// It tells a program how to work with the file: its settings, where it last broke the pages.
    ForThePrograms,
    /// It is about the file and not in the text: who wrote it, its title, how many words it has.
    AboutTheFile,
    /// It says how all of the text looks when nothing special is said, such as its font or the margins. claudia has a look
    /// of its own for that.
    HowAllLooks,
}

/// Lets go of `value`, which is no loss for the reason `why`.
pub(crate) fn let_go<T>(why: LetGo, value: T) {
    // The reason is for whoever reads the call.
    drop((why, value));
}
