use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Program;
use mago_syntax::cst::Trivia;
use mago_syntax::cst::TriviaKind;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Program<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        for trivia in &self.trivia {
            trivia.fingerprint_with_hasher(hasher, names, opts);
        }

        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Trivia<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self.kind {
            TriviaKind::WhiteSpace => {}
            TriviaKind::SingleLineComment | TriviaKind::MultiLineComment | TriviaKind::HashComment => {
                if opts.is_important_comment(self.value) {
                    "comment".hash(hasher);
                    self.value.hash(hasher);
                }
            }
            TriviaKind::DocBlockComment => {
                if opts.is_important_comment(self.value) {
                    "docblock".hash(hasher);
                    self.value.hash(hasher);
                }
            }
        }
    }
}
