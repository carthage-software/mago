use std::borrow::Cow;
use std::collections::hash_map::Entry;

use foldhash::HashMap;
use foldhash::HashSet;

use mago_database::file::File;
use mago_database::file::FileId;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::IssueCollection;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::ascii_lowercase_constant_name_word;
use mago_word::ascii_lowercase_word;
use mago_word::empty_word;
use mago_word::word;
use rayon::prelude::*;

use crate::diff::CodebaseDiff;
use crate::identifier::method::MethodIdentifier;
use crate::issue::ScanningIssueKind;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::metadata::class_like_constant::ClassLikeConstantMetadata;
use crate::metadata::constant::ConstantMetadata;
use crate::metadata::enum_case::EnumCaseMetadata;
use crate::metadata::flags::MetadataFlags;
use crate::metadata::function_like::FunctionLikeMetadata;
use crate::metadata::inherited_methods::collect_inherited_patch_methods;
use crate::metadata::inherited_methods::reset_patch_methods;
use crate::metadata::inherited_methods::resolve_inherited_patch_methods;
use crate::metadata::patch::PATCHABLE_FUNCTION_DOCBLOCK_FLAGS;
use crate::metadata::patch::merge_explicit_docblock_flags;
use crate::metadata::patch::propagate_inherited_docblock_flags;
use crate::metadata::property::PropertyMetadata;
use crate::metadata::property_hook::PropertyHookMetadata;
use crate::metadata::ttype::TypeMetadata;
use crate::reference::SymbolReferences;
use crate::signature::FileSignature;
use crate::symbol::SymbolKind;
use crate::symbol::Symbols;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::object::TObject;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::expander::expand_union;
use crate::ttype::get_mixed;
use crate::ttype::union::TUnion;
use crate::visibility::Visibility;

pub mod attribute;
pub mod class_like;
pub mod class_like_constant;
pub mod constant;
mod entry_spans;
pub mod enum_case;
pub mod flags;
pub mod function_like;
mod inherited_methods;
pub mod parameter;
mod patch;
pub mod property;
pub mod property_hook;
mod trait_adaptation;
pub mod ttype;
pub mod version_constraint;

pub use entry_spans::CodebaseEntrySpans;

/// Lightweight set of keys extracted from a per-file [`CodebaseMetadata`].
///
/// Used by the incremental engine to efficiently remove a file's contributions from the
/// merged codebase without keeping a full `CodebaseMetadata` clone per file.
/// Created via [`CodebaseMetadata::extract_owned_keys()`].
#[derive(Debug, Clone)]
pub struct CodebaseEntryKeys {
    /// Class-like FQCN atoms (also used for symbol removal).
    pub class_like_names: Vec<Word>,
    pub class_like_aliases: Vec<(Word, Word, Span)>,
    /// Function-like `(scope, name)` tuples.
    pub function_like_keys: Vec<(Word, Word)>,
    /// Constant FQN atoms.
    pub constant_names: Vec<Word>,
    /// File IDs that had signatures in this metadata.
    pub file_ids: Vec<FileId>,
}

/// Holds all analyzed information about the symbols, structures, and relationships within a codebase.
///
/// This acts as the central repository for metadata gathered during static analysis,
/// including details about classes, interfaces, traits, enums, functions, constants,
/// their members, inheritance, dependencies, and associated types.
#[derive(Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
#[allow(clippy::unsafe_derive_deserialize)]
pub struct CodebaseMetadata {
    /// Configuration flag: Should types be inferred based on usage patterns?
    pub infer_types_from_usage: bool,
    /// Map from class-like FQCN (`Word`) to its detailed metadata (`ClassLikeMetadata`).
    pub class_likes: WordMap<Box<ClassLikeMetadata>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub class_like_aliases: WordMap<Word>,
    #[cfg_attr(feature = "serde", serde(default))]
    class_like_alias_declarations: WordMap<(Word, Span, MetadataFlags)>,
    #[cfg_attr(feature = "serde", serde(skip, default))]
    class_like_aliases_dirty: bool,
    /// Map from a function/method identifier tuple `(scope_id, function_id)` to its metadata (`FunctionLikeMetadata`).
    /// `scope_id` is the FQCN for methods or often `Word::empty()` for global functions.
    pub function_likes: HashMap<(Word, Word), Box<FunctionLikeMetadata>>,
    /// Stores the kind (Class, Interface, etc.) for every known symbol FQCN.
    pub symbols: Symbols,
    /// Map from global constant FQN (`Word`) to its metadata (`ConstantMetadata`).
    pub constants: WordMap<ConstantMetadata>,
    /// Map from class/interface FQCN to the set of all its descendants (recursive).
    pub all_class_like_descendants: WordMap<WordSet>,
    /// Map from class/interface FQCN to the set of its direct descendants (children).
    pub direct_classlike_descendants: WordMap<WordSet>,
    /// Set of symbols (FQCNs) that are considered safe/validated.
    pub safe_symbols: WordSet,
    /// Set of specific members `(SymbolFQCN, MemberName)` that are considered safe/validated.
    pub safe_symbol_members: HashSet<(Word, Word)>,
    /// Each `FileSignature` contains a hierarchical tree of `DefSignatureNode` representing
    /// top-level symbols (classes, functions, constants) and their nested members (methods, properties).
    pub file_signatures: HashMap<FileId, FileSignature>,
    /// Per-patch class-like metadata, keyed by FQCN.
    ///
    /// Vendor and patch files declare symbols under the same FQCN, so patches cannot share
    /// the `class_likes` map. At most one patch may target a given symbol; a second patch for
    /// the same FQCN is diagnosed as a [`PatchDuplicateTarget`](ScanningIssueKind::PatchDuplicateTarget)
    /// rather than silently overwriting the first. Entries here are folded into `class_likes`
    /// by [`apply_patches_pass`](Self::apply_patches_pass).
    pub patch_class_likes: WordMap<Box<ClassLikeMetadata>>,
    /// Per-patch function-like metadata, keyed by `(scope, name)`.
    ///
    /// The key matches the existing `function_likes` key shape: the FQCN for methods,
    /// `empty_word()` for free functions.
    pub patch_function_likes: HashMap<(Word, Word), Box<FunctionLikeMetadata>>,
    /// Per-patch constant metadata, keyed by FQN.
    pub patch_constants: WordMap<ConstantMetadata>,
}

impl CodebaseMetadata {
    /// Creates a new, empty `CodebaseMetadata` with default values.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn add_class_like_alias(&mut self, alias: Word, target: Word, span: Span, flags: MetadataFlags) {
        let replace =
            self.class_like_alias_declarations.get(&alias).is_none_or(|(_, existing_span, existing_flags)| {
                should_replace_metadata(*existing_flags, *existing_span, flags, span)
            });

        if replace {
            self.class_like_alias_declarations.insert(alias, (target, span, flags));
            self.class_like_aliases_dirty = true;
        }
    }

    #[inline]
    pub fn class_like_alias_declarations(&self) -> impl Iterator<Item = (Word, Word, Span)> + '_ {
        self.class_like_alias_declarations.iter().map(|(alias, (target, span, _))| (*alias, *target, *span))
    }

    pub fn populate_class_like_aliases(&mut self) -> bool {
        if !self.class_like_aliases_dirty {
            return false;
        }

        let previous_aliases = std::mem::take(&mut self.class_like_aliases);
        for alias in previous_aliases.keys().copied() {
            if let Some(metadata) = self.class_likes.get(&alias) {
                self.symbols.add_symbol_name(alias, metadata.kind);
            } else {
                self.symbols.remove(alias);
            }
        }

        for metadata in self.class_likes.values_mut() {
            metadata.aliases.clear();
        }

        let mut aliases = WordMap::default();
        for alias in self.class_like_alias_declarations.keys().copied() {
            if self.class_likes.contains_key(&alias) {
                continue;
            }

            if let Some(actual) = self.resolve_class_like_alias_declaration(alias) {
                aliases.insert(alias, actual);
            }
        }

        let aliases_changed = aliases != previous_aliases;
        self.class_like_aliases = aliases;
        let mut aliased_classes = WordSet::default();
        for (alias, actual) in &self.class_like_aliases {
            let Some(metadata) = self.class_likes.get_mut(actual) else {
                continue;
            };

            metadata.aliases.push(*alias);
            aliased_classes.insert(*actual);
            self.symbols.add_symbol_name(*alias, metadata.kind);
        }

        for actual in aliased_classes {
            if let Some(metadata) = self.class_likes.get_mut(&actual) {
                metadata.aliases.sort_unstable();
            }
        }

        self.class_like_aliases_dirty = false;
        aliases_changed
    }

    fn resolve_class_like_alias_declaration(&self, alias: Word) -> Option<Word> {
        let mut current = self.class_like_alias_declarations.get(&alias)?.0;

        for _ in 0..self.class_like_alias_declarations.len() {
            if self.class_likes.contains_key(&current) {
                return Some(current);
            }

            current = self.class_like_alias_declarations.get(&current)?.0;
        }

        None
    }

    #[inline]
    pub(crate) fn resolve_class_like_word(&self, name: Word) -> Option<Word> {
        if self.class_likes.contains_key(&name) {
            return Some(name);
        }

        if self.class_like_aliases.is_empty() {
            return None;
        }

        self.class_like_aliases.get(&name).copied()
    }

    #[inline]
    pub(crate) fn get_class_like_by_word(&self, name: Word) -> Option<&ClassLikeMetadata> {
        if let Some(metadata) = self.class_likes.get(&name) {
            return Some(metadata.as_ref());
        }

        if self.class_like_aliases.is_empty() {
            return None;
        }

        self.class_like_aliases.get(&name).and_then(|actual| self.class_likes.get(actual)).map(Box::as_ref)
    }

    #[inline]
    fn get_method_by_words(&self, class: Word, method: Word) -> Option<&FunctionLikeMetadata> {
        if let Some(metadata) = self.function_likes.get(&(class, method)) {
            let is_shadowed = metadata.flags.is_built_in()
                && self.class_likes.get(&class).is_some_and(|class_like| class_like.flags.is_user_defined());

            return (!is_shadowed).then_some(metadata.as_ref());
        }

        if self.class_like_aliases.is_empty() {
            return None;
        }

        let actual = self.class_like_aliases.get(&class)?;
        self.function_likes.get(&(*actual, method)).map(Box::as_ref)
    }

    /// Checks if a class exists in the codebase (case-insensitive).
    ///
    /// # Examples
    /// ```ignore
    /// if codebase.class_exists("MyClass") {
    ///     // MyClass is a class
    /// }
    /// ```
    #[inline]
    #[must_use]
    pub fn class_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Class))
    }

    /// Checks if an interface exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn interface_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Interface))
    }

    /// Checks if a trait exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn trait_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Trait))
    }

    /// Checks if an enum exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn enum_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Enum))
    }

    /// Checks if a class-like (class, interface, trait, or enum) exists (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_like_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        self.symbols.contains(lowercase_name)
    }

    /// Checks if a namespace exists (case-insensitive).
    #[inline]
    #[must_use]
    pub fn namespace_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        self.symbols.contains_namespace(lowercase_name)
    }

    /// Checks if a class or trait exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_or_trait_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Class | SymbolKind::Trait))
    }

    /// Checks if a class or interface exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_or_interface_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        matches!(self.symbols.get_kind(lowercase_name), Some(SymbolKind::Class | SymbolKind::Interface))
    }

    /// Checks if a method identifier exists in the codebase.
    #[inline]
    #[must_use]
    pub fn method_identifier_exists(&self, method_id: &MethodIdentifier) -> bool {
        let lowercase_class = method_id.get_class_name().to_ascii_lowercase();
        let lowercase_method = method_id.get_method_name().to_ascii_lowercase();
        self.get_method_by_words(lowercase_class, lowercase_method).is_some()
    }

    /// Checks if a global function exists in the codebase (case-insensitive).
    #[inline]
    #[must_use]
    pub fn function_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        let identifier = (empty_word(), lowercase_name);
        self.function_likes.contains_key(&identifier)
    }

    /// Checks if a global constant exists in the codebase.
    /// The namespace part is case-insensitive, but the constant name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn constant_exists(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_constant_name_word(name);
        self.constants.contains_key(&lowercase_name)
    }

    /// Checks if a method exists on a class-like, including inherited methods (case-insensitive).
    #[inline]
    #[must_use]
    pub fn method_exists(&self, class: &[u8], method: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_method = ascii_lowercase_word(method);
        self.get_class_like_by_word(lowercase_class)
            .is_some_and(|meta| meta.appearing_method_ids.contains_key(&lowercase_method))
    }

    /// Checks if a property exists on a class-like, including inherited properties.
    /// Class name is case-insensitive, property name is case-sensitive.
    /// Sees real declarations only; magic `@property*` tags are reachable through
    /// `ClassLikeMetadata::magic_property_ids`.
    #[inline]
    #[must_use]
    pub fn property_exists(&self, class: &[u8], property: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        self.get_class_like_by_word(lowercase_class)
            .is_some_and(|meta| meta.appearing_property_ids.contains_key(&property_name))
    }

    /// Checks if a magic `@property*` exists on a class-like, including inherited tags.
    /// Class name is case-insensitive, property name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn magic_property_exists(&self, class: &[u8], property: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        self.get_class_like_by_word(lowercase_class)
            .is_some_and(|meta| meta.magic_property_ids.contains_key(&property_name))
    }

    /// Checks if a class constant or enum case exists on a class-like.
    /// Class name is case-insensitive, constant/case name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn class_constant_exists(&self, class: &[u8], constant: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let constant_name = word(constant);
        self.get_class_like_by_word(lowercase_class).is_some_and(|meta| {
            meta.constants.contains_key(&constant_name) || meta.enum_cases.contains_key(&constant_name)
        })
    }

    /// Retrieves metadata for a class (case-insensitive).
    /// Returns `None` if the name doesn't correspond to a class.
    #[inline]
    #[must_use]
    pub fn get_class(&self, name: &[u8]) -> Option<&ClassLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name).filter(|metadata| metadata.kind.is_class())
    }

    /// Retrieves metadata for an interface (case-insensitive).
    #[inline]
    #[must_use]
    pub fn get_interface(&self, name: &[u8]) -> Option<&ClassLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name).filter(|metadata| metadata.kind.is_interface())
    }

    /// Retrieves metadata for a trait (case-insensitive).
    #[inline]
    #[must_use]
    pub fn get_trait(&self, name: &[u8]) -> Option<&ClassLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name).filter(|metadata| metadata.kind.is_trait())
    }

    /// Retrieves metadata for an enum (case-insensitive).
    #[inline]
    #[must_use]
    pub fn get_enum(&self, name: &[u8]) -> Option<&ClassLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name).filter(|metadata| metadata.kind.is_enum())
    }

    /// Retrieves metadata for any class-like structure (case-insensitive).
    #[inline]
    #[must_use]
    pub fn get_class_like(&self, name: &[u8]) -> Option<&ClassLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name)
    }

    /// Retrieves class-like metadata by interned name, ignoring ASCII case.
    #[inline]
    #[must_use]
    pub fn get_class_like_by_name(&self, name: Word) -> Option<&ClassLikeMetadata> {
        self.get_class_like_by_word(name.to_ascii_lowercase())
    }

    /// Retrieves metadata for a global function (case-insensitive).
    #[inline]
    #[must_use]
    pub fn get_function(&self, name: &[u8]) -> Option<&FunctionLikeMetadata> {
        let lowercase_name = ascii_lowercase_word(name);
        let identifier = (empty_word(), lowercase_name);
        self.function_likes.get(&identifier).map(Box::as_ref)
    }

    /// Retrieves metadata for a method (case-insensitive for both class and method names).
    #[inline]
    #[must_use]
    pub fn get_method(&self, class: &[u8], method: &[u8]) -> Option<&FunctionLikeMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_method = ascii_lowercase_word(method);
        self.get_method_by_words(lowercase_class, lowercase_method)
    }

    /// Retrieves metadata for a closure or arrow function by its synthetic
    /// name (e.g. `{closure:src/foo.php:12:5}`).
    #[inline]
    #[must_use]
    pub fn get_closure(&self, synthetic_name: &Word) -> Option<&FunctionLikeMetadata> {
        self.function_likes.get(&(empty_word(), *synthetic_name)).map(Box::as_ref)
    }

    /// Retrieves metadata for a closure declared at the given file and span.
    /// Convenience wrapper that rebuilds the synthetic name and delegates to
    /// [`Self::get_closure`].
    #[inline]
    #[must_use]
    pub fn get_closure_at(&self, file: &File, span: Span) -> Option<&FunctionLikeMetadata> {
        let name = crate::build_synthetic_name("closure", file, span);
        self.get_closure(&name)
    }

    /// Retrieves method metadata by `MethodIdentifier`.
    #[inline]
    #[must_use]
    pub fn get_method_by_id(&self, method_id: &MethodIdentifier) -> Option<&FunctionLikeMetadata> {
        let lowercase_class = method_id.get_class_name().to_ascii_lowercase();
        let lowercase_method = method_id.get_method_name().to_ascii_lowercase();
        self.get_method_by_words(lowercase_class, lowercase_method)
    }

    pub(crate) fn can_replace_inherited_method(&self, current: MethodIdentifier, parent: Word) -> bool {
        let Some(method) = self.get_method_by_id(&current) else { return false };
        method.method_metadata.as_ref().is_some_and(|metadata| metadata.is_abstract)
            || (method.flags.is_magic_method()
                && self.class_likes.get(&current.get_class_name()).is_some_and(|class| class.kind.is_trait())
                && self.class_likes.get(&parent).is_some_and(|class| !class.kind.is_trait()))
    }

    /// Retrieves the declaring method metadata, following the inheritance chain.
    /// This finds where the method is actually implemented.
    #[inline]
    #[must_use]
    pub fn get_declaring_method(&self, class: &[u8], method: &[u8]) -> Option<&FunctionLikeMetadata> {
        let method_id = MethodIdentifier::new(word(class), word(method));
        self.get_declaring_method_by_id(&method_id)
    }

    /// Retrieves the declaring method by identifier, following inheritance and ignoring ASCII case.
    #[inline]
    #[must_use]
    pub fn get_declaring_method_by_id(&self, method_id: &MethodIdentifier) -> Option<&FunctionLikeMetadata> {
        self.get_method_by_id(&self.get_declaring_method_identifier(method_id))
    }

    /// Retrieves metadata for any function-like construct (function, method, or closure).
    /// This is a convenience method that delegates to the appropriate getter based on the identifier type.
    #[inline]
    #[must_use]
    pub fn get_function_like(
        &self,
        identifier: &crate::identifier::function_like::FunctionLikeIdentifier,
    ) -> Option<&FunctionLikeMetadata> {
        use crate::identifier::function_like::FunctionLikeIdentifier;
        match identifier {
            FunctionLikeIdentifier::Function(name) => {
                self.function_likes.get(&(empty_word(), name.to_ascii_lowercase())).map(Box::as_ref)
            }
            FunctionLikeIdentifier::Method(class, method) => {
                self.get_method_by_id(&MethodIdentifier::new(*class, *method))
            }
            FunctionLikeIdentifier::Closure(name) => self.get_closure(name),
        }
    }

    /// Retrieves metadata for a global constant.
    /// Namespace lookup is case-insensitive, constant name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn get_constant(&self, name: &[u8]) -> Option<&ConstantMetadata> {
        let lowercase_name = ascii_lowercase_constant_name_word(name);
        self.constants.get(&lowercase_name)
    }

    /// The constant a docblock type name refers to when no class-like has that name: the
    /// namespaced constant, or else the global constant of the same short name.
    #[inline]
    #[must_use]
    pub fn get_constant_name_of_type_reference(&self, name: &[u8]) -> Option<Word> {
        let constant_name = ascii_lowercase_constant_name_word(name);
        if self.constants.contains_key(&constant_name) {
            return Some(constant_name);
        }

        let short_name =
            name.rsplit(|byte| *byte == b'\\').next().filter(|short_name| short_name.len() < name.len())?;
        let short_name = word(short_name);

        self.constants.contains_key(&short_name).then_some(short_name)
    }

    /// The declaration name span of a top-level symbol named `name`: a
    /// class-like (class/interface/trait/enum), a function, or a constant.
    ///
    /// Prefers the symbol's name span over its full declaration span, so callers
    /// land on the identifier rather than the whole declaration body. The lookup
    /// is case-insensitive, like every symbol lookup here.
    #[inline]
    #[must_use]
    pub fn span_of(&self, name: &[u8]) -> Option<Span> {
        if let Some(meta) = self.get_class_like(name) {
            return Some(meta.name_span.unwrap_or(meta.span));
        }

        if let Some(meta) = self.get_function(name) {
            return Some(meta.name_span.unwrap_or(meta.span));
        }

        self.get_constant(name).map(|meta| meta.span)
    }

    /// Retrieves metadata for a class constant.
    /// Class name is case-insensitive, constant name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn get_class_constant(&self, class: &[u8], constant: &[u8]) -> Option<&ClassLikeConstantMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let constant_name = word(constant);
        self.get_class_like_by_word(lowercase_class).and_then(|meta| meta.constants.get(&constant_name))
    }

    /// Retrieves metadata for an enum case.
    #[inline]
    #[must_use]
    pub fn get_enum_case(&self, class: &[u8], case: &[u8]) -> Option<&EnumCaseMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let case_name = word(case);
        self.get_class_like_by_word(lowercase_class).and_then(|meta| meta.enum_cases.get(&case_name))
    }

    /// Retrieves metadata for a property directly from the class where it's declared.
    /// Class name is case-insensitive, property name is case-sensitive.
    /// Sees real declarations only; magic `@property*` tags are reachable through
    /// `ClassLikeMetadata::magic_property_ids`.
    #[inline]
    #[must_use]
    pub fn get_property(&self, class: &[u8], property: &[u8]) -> Option<&PropertyMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        self.get_class_like_by_word(lowercase_class)?.properties.get(&property_name)
    }

    /// Retrieves magic `@property*` metadata declared directly on a class-like.
    /// Class name is case-insensitive, property name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn get_magic_property(&self, class: &[u8], property: &[u8]) -> Option<&PropertyMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        self.get_class_like_by_word(lowercase_class)?.magic_properties.get(&property_name)
    }

    /// Retrieves the property metadata, potentially from a parent class if inherited.
    #[inline]
    #[must_use]
    pub fn get_declaring_property(&self, class: &[u8], property: &[u8]) -> Option<&PropertyMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        let declaring_class =
            self.get_class_like_by_word(lowercase_class)?.declaring_property_ids.get(&property_name)?;
        self.class_likes.get(declaring_class)?.properties.get(&property_name)
    }

    #[must_use]
    pub fn get_property_flags(&self, class: &[u8], property: &[u8]) -> Option<MetadataFlags> {
        let class_metadata = self.get_class_like(class)?;
        let property_name = word(property);
        let declaring_metadata = self.class_likes.get(class_metadata.declaring_property_ids.get(&property_name)?)?;

        Some(self.get_property_flags_on(
            class_metadata,
            declaring_metadata,
            declaring_metadata.properties.get(&property_name)?,
        ))
    }

    #[must_use]
    pub fn get_property_flags_on(
        &self,
        class: &ClassLikeMetadata,
        declaring_class: &ClassLikeMetadata,
        property: &PropertyMetadata,
    ) -> MetadataFlags {
        if property.flags.is_readonly() || property.flags.is_static() || !property.hooks.is_empty() {
            return property.flags;
        }

        if class.flags.promises_readonly_properties() || declaring_class.flags.promises_readonly_properties() {
            return property.flags | MetadataFlags::READONLY | MetadataFlags::DOCBLOCK_READONLY;
        }

        if !class.overridden_property_ids.contains_key(&property.name.0) {
            return property.flags;
        }

        class
            .all_parent_classes
            .iter()
            .filter_map(|parent| self.class_likes.get(parent)?.properties.get(&property.name.0))
            .filter(|overridden| overridden.flags.is_docblock_readonly() && !overridden.read_visibility.is_private())
            .fold(property.flags, |flags, overridden| {
                flags
                    | (overridden.flags
                        & (MetadataFlags::READONLY
                            | MetadataFlags::DOCBLOCK_READONLY
                            | MetadataFlags::ALLOWS_PRIVATE_MUTATION))
            })
    }

    /// Retrieves magic `@property*` metadata, potentially from an inherited tag.
    /// Class name is case-insensitive, property name is case-sensitive.
    #[inline]
    #[must_use]
    pub fn get_declaring_magic_property(&self, class: &[u8], property: &[u8]) -> Option<&PropertyMetadata> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        let declaring_class = self.get_class_like_by_word(lowercase_class)?.magic_property_ids.get(&property_name)?;
        self.class_likes.get(declaring_class)?.magic_properties.get(&property_name)
    }
    // Type Resolution

    /// Gets the type of a property, resolving it from the declaring class if needed.
    #[inline]
    #[must_use]
    pub fn get_property_type(&self, class: &[u8], property: &[u8]) -> Option<&TUnion> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        let declaring_class =
            self.get_class_like_by_word(lowercase_class)?.declaring_property_ids.get(&property_name)?;
        let property_meta = self.class_likes.get(declaring_class)?.properties.get(&property_name)?;
        property_meta.type_metadata.as_ref().map(|tm| &tm.type_union)
    }

    /// Gets the type of a class constant, considering both type hints and inferred types.
    #[must_use]
    pub fn get_class_constant_type<'meta>(&'meta self, class: &[u8], constant: &[u8]) -> Option<Cow<'meta, TUnion>> {
        let lowercase_class = ascii_lowercase_word(class);
        let constant_name = word(constant);
        let class_meta = self.get_class_like_by_word(lowercase_class)?;

        // Check if it's an enum case
        if class_meta.kind.is_enum() && class_meta.enum_cases.contains_key(&constant_name) {
            let atomic = TAtomic::Object(TObject::new_enum_case(class_meta.original_name, constant_name));
            return Some(Cow::Owned(TUnion::from_atomic(atomic)));
        }

        // It's a regular class constant
        let constant_meta = class_meta.constants.get(&constant_name)?;

        Some(Cow::Owned(self.get_expanded_class_constant_type(class_meta, constant_meta)))
    }

    /// Computes the type of a class constant the same way the analyzer does for a
    /// class constant access: the `@var` docblock type wins, otherwise the inferred
    /// type is preferred over the declared one. References inside the type, such as
    /// enum cases (`Locale::DeDe`), are expanded.
    fn get_expanded_class_constant_type(
        &self,
        class_meta: &ClassLikeMetadata,
        constant_meta: &ClassLikeConstantMetadata,
    ) -> TUnion {
        let mut constant_type = if let Some(type_metadata) = &constant_meta.type_metadata
            && type_metadata.from_docblock
        {
            type_metadata.type_union.clone()
        } else {
            constant_meta
                .inferred_type
                .clone()
                .or_else(|| constant_meta.type_metadata.as_ref().map(|type_metadata| type_metadata.type_union.clone()))
                .unwrap_or_else(get_mixed)
        };

        expand_union(
            self,
            &mut constant_type,
            &TypeExpansionOptions {
                self_class: Some(class_meta.name),
                static_class_type: StaticClassType::Name(class_meta.name),
                function_is_final: class_meta.flags.is_final(),
                ..Default::default()
            },
        );

        constant_meta.narrow_to_native_type(constant_type, class_meta.name, self)
    }
    // Inheritance Queries

    /// Checks if a child class extends a parent class (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_extends(&self, child: &[u8], parent: &[u8]) -> bool {
        let lowercase_child = ascii_lowercase_word(child);
        let lowercase_parent = ascii_lowercase_word(parent);
        let Some(metadata) = self.get_class_like_by_word(lowercase_child) else {
            return false;
        };

        if metadata.all_parent_classes.contains(&lowercase_parent) {
            return true;
        }

        if self.class_like_aliases.is_empty() || self.class_likes.contains_key(&lowercase_parent) {
            return false;
        }

        self.class_like_aliases
            .get(&lowercase_parent)
            .is_some_and(|actual| metadata.all_parent_classes.contains(actual))
    }

    /// Checks if a class implements an interface (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_implements(&self, class: &[u8], interface: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_interface = ascii_lowercase_word(interface);
        let Some(metadata) = self.get_class_like_by_word(lowercase_class) else {
            return false;
        };

        if metadata.all_parent_interfaces.contains(&lowercase_interface) {
            return true;
        }

        if self.class_like_aliases.is_empty() || self.class_likes.contains_key(&lowercase_interface) {
            return false;
        }

        self.class_like_aliases
            .get(&lowercase_interface)
            .is_some_and(|actual| metadata.all_parent_interfaces.contains(actual))
    }

    /// Checks if a class uses a trait (case-insensitive).
    #[inline]
    #[must_use]
    pub fn class_uses_trait(&self, class: &[u8], trait_name: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_trait = ascii_lowercase_word(trait_name);
        let Some(metadata) = self.get_class_like_by_word(lowercase_class) else {
            return false;
        };

        if metadata.used_traits.contains(&lowercase_trait) {
            return true;
        }

        if self.class_like_aliases.is_empty() || self.class_likes.contains_key(&lowercase_trait) {
            return false;
        }

        self.class_like_aliases.get(&lowercase_trait).is_some_and(|actual| metadata.used_traits.contains(actual))
    }

    #[must_use]
    pub fn get_trait_user(&self, class: Word, trait_name: Word) -> Option<&ClassLikeMetadata> {
        let trait_name = self.get_class_like_by_name(trait_name).filter(|metadata| metadata.kind.is_trait())?.name;
        let mut candidate = self.get_class_like_by_name(class);
        while let Some(metadata) = candidate {
            if metadata
                .direct_trait_names()
                .any(|name| name == trait_name || self.class_uses_trait(name.as_bytes(), trait_name.as_bytes()))
            {
                return Some(metadata);
            }

            candidate = metadata.direct_parent_class.and_then(|parent| self.get_class_like_by_name(parent));
        }

        None
    }

    #[must_use]
    pub fn get_self_class_of_method(&self, class: Word, method_id: &MethodIdentifier) -> Option<&ClassLikeMetadata> {
        let declaring_class = self.get_class_like_by_name(method_id.get_class_name())?;
        if declaring_class.kind.is_trait() {
            self.get_trait_user(class, declaring_class.name)
        } else {
            Some(declaring_class)
        }
    }

    /// Checks if child is an instance of parent (via extends or implements).
    #[inline]
    #[must_use]
    pub fn is_instance_of(&self, child: &[u8], parent: &[u8]) -> bool {
        if child == parent {
            return true;
        }

        let lowercase_child = ascii_lowercase_word(child);
        let lowercase_parent = ascii_lowercase_word(parent);

        if lowercase_child == lowercase_parent {
            return true;
        }

        let Some(metadata) = self.get_class_like_by_word(lowercase_child) else {
            return false;
        };

        let matches = |parent| {
            metadata.name == parent
                || metadata.all_parent_classes.contains(&parent)
                || metadata.all_parent_interfaces.contains(&parent)
                || metadata.used_traits.contains(&parent)
                || metadata.require_extends.contains(&parent)
                || metadata.require_implements.contains(&parent)
        };

        if matches(lowercase_parent) {
            return true;
        }

        if self.class_like_aliases.is_empty() || self.class_likes.contains_key(&lowercase_parent) {
            return false;
        }

        self.class_like_aliases.get(&lowercase_parent).is_some_and(|actual| matches(*actual))
    }

    /// Checks if the given name is an enum or final class.
    #[inline]
    #[must_use]
    pub fn is_enum_or_final_class(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        self.get_class_like_by_word(lowercase_name).is_some_and(|meta| meta.kind.is_enum() || meta.flags.is_final())
    }

    #[must_use]
    pub fn can_be_enum(&self, name: &[u8]) -> bool {
        !self.class_exists(name)
            && ![b"stringable".as_slice(), b"throwable", b"serializable", b"datetimeinterface"]
                .iter()
                .any(|interface| self.is_instance_of(name, interface))
    }

    #[must_use]
    pub fn can_share_enum(&self, first: &[u8], second: &[u8]) -> bool {
        (self.can_be_enum(second) || !self.is_instance_of(first, b"unitenum"))
            && (self.can_be_enum(first) || !self.is_instance_of(second, b"unitenum"))
    }

    /// Checks if a class-like can be part of an intersection.
    /// Generally, only final classes and enums cannot be intersected.
    #[inline]
    #[must_use]
    pub fn is_inheritable(&self, name: &[u8]) -> bool {
        let lowercase_name = ascii_lowercase_word(name);
        match self.symbols.get_kind(lowercase_name) {
            Some(SymbolKind::Class) => {
                self.get_class_like_by_word(lowercase_name).is_some_and(|meta| !meta.flags.is_final())
            }
            Some(SymbolKind::Enum) => false,
            Some(SymbolKind::Interface | SymbolKind::Trait) | None => true,
        }
    }

    /// Gets all descendants of a class (recursive).
    #[inline]
    #[must_use]
    pub fn get_class_descendants(&self, class: &[u8]) -> WordSet {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_class = self.resolve_class_like_word(lowercase_class).unwrap_or(lowercase_class);
        let mut all_descendants = WordSet::default();
        let mut queue = vec![&lowercase_class];
        let mut visited = WordSet::default();
        visited.insert(lowercase_class);

        while let Some(current_name) = queue.pop() {
            if let Some(direct_descendants) = self.direct_classlike_descendants.get(current_name) {
                for descendant in direct_descendants {
                    if visited.insert(*descendant) {
                        all_descendants.insert(*descendant);
                        queue.push(descendant);
                    }
                }
            }
        }

        all_descendants
    }

    /// Gets all ancestors of a class (parents + interfaces).
    #[inline]
    #[must_use]
    pub fn get_class_ancestors(&self, class: &[u8]) -> WordSet {
        let lowercase_class = ascii_lowercase_word(class);
        let mut ancestors = WordSet::default();
        if let Some(meta) = self.get_class_like_by_word(lowercase_class) {
            ancestors.extend(meta.all_parent_classes.iter().copied());
            ancestors.extend(meta.all_parent_interfaces.iter().copied());
        }
        ancestors
    }

    /// Gets the class where a method is declared (following inheritance).
    #[inline]
    #[must_use]
    pub fn get_declaring_method_class(&self, class: &[u8], method: &[u8]) -> Option<Word> {
        self.get_declaring_method_class_by_id(&MethodIdentifier::new(
            ascii_lowercase_word(class),
            ascii_lowercase_word(method),
        ))
    }

    /// Gets the declaring class of an interned method name, ignoring ASCII case.
    #[inline]
    #[must_use]
    pub fn get_declaring_method_class_by_id(&self, method: &MethodIdentifier) -> Option<Word> {
        let lowercase_class = method.get_class_name().to_ascii_lowercase();
        let lowercase_method = method.get_method_name().to_ascii_lowercase();

        self.get_class_like_by_word(lowercase_class)?
            .declaring_method_ids
            .get(&lowercase_method)
            .map(|method_id| method_id.get_class_name())
    }

    /// Gets the declaring method identifier for a method.
    #[must_use]
    pub fn get_declaring_method_identifier(&self, method_id: &MethodIdentifier) -> MethodIdentifier {
        let lowercase_class = method_id.get_class_name().to_ascii_lowercase();
        let lowercase_method = method_id.get_method_name().to_ascii_lowercase();

        let Some(class_meta) = self.get_class_like_by_word(lowercase_class) else {
            return *method_id;
        };

        if let Some(declaring_method_id) = class_meta.declaring_method_ids.get(&lowercase_method) {
            return *declaring_method_id;
        }

        if class_meta.flags.is_abstract()
            && let Some(overridden_map) = class_meta.overridden_method_ids.get(&lowercase_method)
            && let Some((_, first_method_id)) = overridden_map.first()
        {
            return *first_method_id;
        }

        *method_id
    }

    /// Checks if a method is overriding a parent method.
    #[inline]
    #[must_use]
    pub fn method_is_overriding(&self, class: &[u8], method: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_method = ascii_lowercase_word(method);
        self.get_class_like_by_word(lowercase_class)
            .is_some_and(|meta| meta.overridden_method_ids.contains_key(&lowercase_method))
    }

    /// Checks if a method is abstract.
    #[inline]
    #[must_use]
    pub fn method_is_abstract(&self, class: &[u8], method: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_method = ascii_lowercase_word(method);
        self.get_method_by_words(lowercase_class, lowercase_method)
            .and_then(|meta| meta.method_metadata.as_ref())
            .is_some_and(|method_meta| method_meta.is_abstract)
    }

    /// Checks if a method is final.
    #[inline]
    #[must_use]
    pub fn method_is_final(&self, class: &[u8], method: &[u8]) -> bool {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_method = ascii_lowercase_word(method);
        let Some(class) = self.get_class_like_by_word(lowercase_class) else { return false };
        let declaring = self.get_declaring_method_identifier(&MethodIdentifier::new(lowercase_class, lowercase_method));
        self.get_method_by_id(&declaring)
            .and_then(|meta| meta.method_metadata.as_ref())
            .is_some_and(|method| method.is_final)
            || self.effective_trait_method_modifiers(class, lowercase_method, declaring).is_final
    }

    /// Gets a method's visibility through inheritance and trait adaptations.
    /// The nearest visibility adaptation wins; otherwise the source declaration supplies it.
    #[inline]
    #[must_use]
    pub fn get_method_visibility(&self, class: &[u8], method: &[u8]) -> Option<Visibility> {
        self.get_method_visibility_by_id(&MethodIdentifier::new(
            ascii_lowercase_word(class),
            ascii_lowercase_word(method),
        ))
    }

    /// Gets a method's visibility from interned names, including trait visibility overrides.
    #[inline]
    #[must_use]
    pub fn get_method_visibility_by_id(&self, method: &MethodIdentifier) -> Option<Visibility> {
        let lowercase_class = method.get_class_name().to_ascii_lowercase();
        let lowercase_method = method.get_method_name().to_ascii_lowercase();
        let class_meta = self.get_class_like_by_word(lowercase_class)?;

        let declaring = *class_meta.declaring_method_ids.get(&lowercase_method)?;
        self.effective_trait_method_modifiers(class_meta, lowercase_method, declaring).visibility.or_else(|| {
            self.get_method_by_id(&declaring)
                .and_then(|meta| meta.method_metadata.as_ref())
                .map(|method| method.visibility)
        })
    }

    /// Gets thrown types for a function-like, including inherited throws.
    #[must_use]
    pub fn get_function_like_thrown_types<'meta>(
        &'meta self,
        class_like: Option<&'meta ClassLikeMetadata>,
        function_like: &'meta FunctionLikeMetadata,
    ) -> &'meta [TypeMetadata] {
        if !function_like.thrown_types.is_empty() {
            return function_like.thrown_types.as_slice();
        }

        if !function_like.kind.is_method() {
            return &[];
        }

        let Some(class_like) = class_like else {
            return &[];
        };

        let method_name = &function_like.name;

        if let Some(overridden_map) = class_like.overridden_method_ids.get(method_name) {
            for (parent_class_name, parent_method_id) in overridden_map.iter() {
                if class_like.name.as_bytes().eq_ignore_ascii_case(parent_class_name.as_bytes()) {
                    continue; // Skip self-recursion if the method overrides itself
                }

                let Some(parent_class) = self.class_likes.get(parent_class_name) else {
                    continue;
                };

                let parent_method_key = (parent_method_id.get_class_name(), parent_method_id.get_method_name());
                if let Some(parent_method) = self.function_likes.get(&parent_method_key) {
                    let thrown = self.get_function_like_thrown_types(Some(parent_class), parent_method);
                    if !thrown.is_empty() {
                        return thrown;
                    }
                }
            }
        }

        &[]
    }

    #[must_use]
    pub fn get_property_hook_thrown_types<'meta>(
        &'meta self,
        class_like: &'meta ClassLikeMetadata,
        property_name: Word,
        hook: &'meta PropertyHookMetadata,
    ) -> &'meta [TypeMetadata] {
        if !hook.thrown_types.is_empty() {
            return hook.thrown_types.as_slice();
        }

        let Some(parent_class_names) = class_like.overridden_property_ids.get(&property_name) else {
            return &[];
        };

        for parent_class_name in parent_class_names {
            if *parent_class_name == class_like.name {
                continue;
            }

            let Some(parent_class) = self.class_likes.get(parent_class_name) else {
                continue;
            };

            let Some(parent_hook) =
                parent_class.properties.get(&property_name).and_then(|property| property.hooks.get(&hook.name))
            else {
                continue;
            };

            let thrown = self.get_property_hook_thrown_types(parent_class, property_name, parent_hook);
            if !thrown.is_empty() {
                return thrown;
            }
        }

        &[]
    }

    /// Gets the class where a property is declared.
    /// Sees real declarations only; magic `@property*` tags are reachable through
    /// `ClassLikeMetadata::magic_property_ids`.
    #[inline]
    #[must_use]
    pub fn get_declaring_property_class(&self, class: &[u8], property: &[u8]) -> Option<Word> {
        let lowercase_class = ascii_lowercase_word(class);
        let property_name = word(property);
        self.get_class_like_by_word(lowercase_class)?.declaring_property_ids.get(&property_name).copied()
    }

    /// Gets all descendants of a class (recursive).
    #[must_use]
    pub fn get_all_descendants(&self, class: &[u8]) -> WordSet {
        let lowercase_class = ascii_lowercase_word(class);
        let lowercase_class = self.resolve_class_like_word(lowercase_class).unwrap_or(lowercase_class);
        let mut all_descendants = WordSet::default();
        let mut queue = vec![&lowercase_class];
        let mut visited = WordSet::default();
        visited.insert(lowercase_class);

        while let Some(current_name) = queue.pop() {
            if let Some(direct_descendants) = self.direct_classlike_descendants.get(current_name) {
                for descendant in direct_descendants {
                    if visited.insert(*descendant) {
                        all_descendants.insert(*descendant);
                        queue.push(descendant);
                    }
                }
            }
        }

        all_descendants
    }

    /// Generates the synthetic display name for an anonymous class based on
    /// its declaring file and span. Delegates to [`crate::get_anonymous_class_name`].
    #[must_use]
    pub fn get_anonymous_class_name(file: &File, span: Span) -> Word {
        crate::get_anonymous_class_name(file, span)
    }

    /// Retrieves the metadata for an anonymous class based on its declaring
    /// file and span.
    #[must_use]
    pub fn get_anonymous_class(&self, file: &File, span: Span) -> Option<&ClassLikeMetadata> {
        let name = Self::get_anonymous_class_name(file, span);
        self.get_class_like_by_name(name)
    }

    /// Gets the file signature for a given file ID.
    ///
    /// # Arguments
    ///
    /// * `file_id` - The file identifier
    ///
    /// # Returns
    ///
    /// A reference to the `FileSignature` if it exists, or `None` if the file has no signature.
    #[inline]
    #[must_use]
    pub fn get_file_signature(&self, file_id: &FileId) -> Option<&FileSignature> {
        self.file_signatures.get(file_id)
    }

    /// Adds or updates a file signature for a given file ID.
    ///
    /// # Arguments
    ///
    /// * `file_id` - The file identifier
    /// * `signature` - The file signature
    ///
    /// # Returns
    ///
    /// The previous `FileSignature` if it existed.
    #[inline]
    pub fn set_file_signature(&mut self, file_id: FileId, mut signature: FileSignature) -> Option<FileSignature> {
        signature.add_constants(self.constants.values().filter(|constant| constant.span.file_id == file_id));
        self.file_signatures.insert(file_id, signature)
    }

    /// Marks safe symbols based on diff and invalidation cascade.
    ///
    /// After this function runs, `self.safe_symbols` and `self.safe_symbol_members`
    /// will contain all symbols that can be safely skipped during analysis.
    ///
    /// # Arguments
    ///
    /// * `diff` - The computed diff between old and new code
    /// * `references` - Symbol reference graph from previous run
    ///
    /// # Returns
    /// Returns the logical names of files whose top-level code references an invalidated
    /// symbol. Returns `None` if the cascade was too large to compute.
    pub fn mark_safe_symbols(&mut self, diff: &CodebaseDiff, references: &SymbolReferences) -> Option<WordSet> {
        let (invalid_symbols, partially_invalid, invalid_files) = references.get_invalid_symbols(diff)?;

        // Mark all symbols in 'keep' set as safe (unless invalidated by cascade)
        for keep_symbol in diff.get_keep() {
            if !invalid_symbols.contains(keep_symbol) {
                if keep_symbol.1.is_empty() {
                    // Top-level symbol (class, function, constant)
                    if !partially_invalid.contains(&keep_symbol.0) {
                        self.safe_symbols.insert(keep_symbol.0);
                    }
                } else {
                    // Member (method, property, class constant)
                    self.safe_symbol_members.insert(*keep_symbol);
                }
            }
        }

        Some(invalid_files)
    }

    /// Merges information from another `CodebaseMetadata` into this one.
    ///
    /// When both metadata have the same priority, the one with the smaller span is kept
    /// for deterministic results regardless of scan order.
    pub fn extend(&mut self, other: CodebaseMetadata) {
        let class_likes_changed = !other.class_likes.is_empty();
        for (k, mut v) in other.class_likes {
            match self.class_likes.entry(k) {
                Entry::Occupied(mut entry) => {
                    if should_replace_metadata(entry.get().flags, entry.get().span, v.flags, v.span) {
                        v.version_constraint.merge(entry.get().version_constraint.clone());
                        entry.insert(v);
                    } else {
                        entry.get_mut().version_constraint.merge(v.version_constraint);
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v);
                }
            }
        }

        if class_likes_changed && !self.class_like_alias_declarations.is_empty() {
            self.class_like_aliases_dirty = true;
        }

        self.merge_class_like_alias_declarations(other.class_like_alias_declarations);

        merge_function_likes(&mut self.function_likes, other.function_likes);

        for (k, mut v) in other.constants {
            match self.constants.entry(k) {
                Entry::Occupied(mut entry) => {
                    let combined_type = combine_defined_constant_types(entry.get(), &v);
                    if should_replace_metadata(entry.get().flags, entry.get().span, v.flags, v.span) {
                        v.version_constraint.merge(entry.get().version_constraint.clone());
                        entry.insert(v);
                    } else {
                        entry.get_mut().version_constraint.merge(v.version_constraint);
                    }

                    if combined_type.is_some() {
                        entry.get_mut().inferred_type = combined_type;
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v);
                }
            }
        }

        self.symbols.extend(other.symbols);

        for (k, v) in other.all_class_like_descendants {
            self.all_class_like_descendants.entry(k).or_default().extend(v);
        }

        for (k, v) in other.direct_classlike_descendants {
            self.direct_classlike_descendants.entry(k).or_default().extend(v);
        }

        for (file_id, signature) in other.file_signatures {
            self.file_signatures.entry(file_id).insert_entry(signature);
        }

        self.safe_symbols.extend(other.safe_symbols);
        self.safe_symbol_members.extend(other.safe_symbol_members);
        self.infer_types_from_usage |= other.infer_types_from_usage;
        self.merge_patch_class_likes(other.patch_class_likes);
        self.merge_patch_function_likes(other.patch_function_likes);
        self.merge_patch_constants(other.patch_constants);
    }

    /// Merges file metadata in order, with function metadata on a separate worker.
    pub fn extend_many_parallel(&mut self, mut others: Vec<Self>) {
        if others.len() < 128 || rayon::current_num_threads() == 1 {
            for other in others {
                self.extend(other);
            }
            return;
        }

        let mut function_likes = std::mem::take(&mut self.function_likes);
        let mut symbols = std::mem::take(&mut self.symbols);
        let (functions, partial_symbols): (Vec<_>, Vec<_>) = others
            .par_iter_mut()
            .map(|other| (std::mem::take(&mut other.function_likes), std::mem::take(&mut other.symbols)))
            .unzip();
        rayon::join(
            || {
                function_likes.reserve(functions.iter().map(HashMap::len).sum());
                for incoming in functions {
                    merge_function_likes(&mut function_likes, incoming);
                }
                function_likes.shrink_to_fit();
            },
            || {
                rayon::join(
                    || {
                        for incoming in partial_symbols {
                            symbols.extend(incoming);
                        }
                    },
                    || {
                        for other in others {
                            self.extend(other);
                        }
                    },
                );
            },
        );
        self.function_likes = function_likes;
        self.symbols = symbols;
    }

    /// Extends this codebase with another by reference, cloning only individual entries.
    ///
    /// This is more efficient than `extend(other.clone())` because it avoids allocating
    /// a full clone of the source metadata's outer HashMap/WordMap structures. Only
    /// individual entries that need insertion are cloned.
    pub fn extend_ref(&mut self, other: &CodebaseMetadata) {
        let class_likes_changed = !other.class_likes.is_empty();
        for (k, v) in &other.class_likes {
            match self.class_likes.entry(*k) {
                Entry::Occupied(mut entry) => {
                    if should_replace_metadata(entry.get().flags, entry.get().span, v.flags, v.span) {
                        let mut new = v.clone();
                        new.version_constraint.merge(entry.get().version_constraint.clone());
                        entry.insert(new);
                    } else {
                        entry.get_mut().version_constraint.merge(v.version_constraint.clone());
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v.clone());
                }
            }
        }

        if class_likes_changed && !self.class_like_alias_declarations.is_empty() {
            self.class_like_aliases_dirty = true;
        }

        self.merge_class_like_alias_declarations(
            other.class_like_alias_declarations.iter().map(|(alias, declaration)| (*alias, *declaration)),
        );

        for (k, v) in &other.function_likes {
            match self.function_likes.entry(*k) {
                Entry::Occupied(mut entry) => {
                    if should_replace_function_like(entry.get(), v) {
                        let mut new = v.clone();
                        new.version_constraint.merge(entry.get().version_constraint.clone());
                        entry.insert(new);
                    } else {
                        entry.get_mut().version_constraint.merge(v.version_constraint.clone());
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v.clone());
                }
            }
        }

        for (k, v) in &other.constants {
            match self.constants.entry(*k) {
                Entry::Occupied(mut entry) => {
                    let combined_type = combine_defined_constant_types(entry.get(), v);
                    if should_replace_metadata(entry.get().flags, entry.get().span, v.flags, v.span) {
                        let mut new = v.clone();
                        new.version_constraint.merge(entry.get().version_constraint.clone());
                        entry.insert(new);
                    } else {
                        entry.get_mut().version_constraint.merge(v.version_constraint.clone());
                    }

                    if combined_type.is_some() {
                        entry.get_mut().inferred_type = combined_type;
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v.clone());
                }
            }
        }

        self.symbols.extend_ref(&other.symbols);

        for (k, v) in &other.all_class_like_descendants {
            self.all_class_like_descendants.entry(*k).or_default().extend(v.iter().copied());
        }

        for (k, v) in &other.direct_classlike_descendants {
            self.direct_classlike_descendants.entry(*k).or_default().extend(v.iter().copied());
        }

        for (k, v) in &other.file_signatures {
            self.file_signatures.insert(*k, v.clone());
        }
        self.safe_symbols.extend(other.safe_symbols.iter().copied());
        self.safe_symbol_members.extend(other.safe_symbol_members.iter().copied());
        self.infer_types_from_usage |= other.infer_types_from_usage;
        self.merge_patch_class_likes(other.patch_class_likes.iter().map(|(k, v)| (*k, v.clone())));
        self.merge_patch_function_likes(other.patch_function_likes.iter().map(|(k, v)| (*k, v.clone())));
        self.merge_patch_constants(other.patch_constants.iter().map(|(k, v)| (*k, v.clone())));
    }

    fn merge_class_like_alias_declarations(
        &mut self,
        declarations: impl IntoIterator<Item = (Word, (Word, Span, MetadataFlags))>,
    ) {
        for (alias, (target, span, flags)) in declarations {
            self.add_class_like_alias(alias, target, span, flags);
        }
    }

    /// Merges patch class-likes from another codebase, diagnosing collisions.
    ///
    /// At most one patch may target a given symbol. When two patches collide, the first-merged
    /// entry is kept and a [`PatchDuplicateTarget`](ScanningIssueKind::PatchDuplicateTarget)
    /// diagnostic referencing both sites is attached to it, rather than letting one silently
    /// overwrite the other in hash-order.
    fn merge_patch_class_likes(&mut self, incoming: impl IntoIterator<Item = (Word, Box<ClassLikeMetadata>)>) {
        for (k, v) in incoming {
            match self.patch_class_likes.entry(k) {
                Entry::Occupied(mut entry) => {
                    let diagnostic = duplicate_patch_class_diagnostic(entry.get(), &v);
                    entry.get_mut().issues.push(diagnostic);
                }
                Entry::Vacant(entry) => {
                    entry.insert(v);
                }
            }
        }
    }

    /// Merges patch function-likes from another codebase, diagnosing collisions on free
    /// functions. Method collisions are subsumed by the enclosing class's duplicate
    /// diagnostic, so only keys with an empty class component are reported here.
    fn merge_patch_function_likes(
        &mut self,
        incoming: impl IntoIterator<Item = ((Word, Word), Box<FunctionLikeMetadata>)>,
    ) {
        for (k, v) in incoming {
            match self.patch_function_likes.entry(k) {
                Entry::Occupied(mut entry) => {
                    if k.0.is_empty() {
                        let diagnostic = duplicate_patch_function_diagnostic(entry.get(), &v);
                        entry.get_mut().issues.push(diagnostic);
                    }
                }
                Entry::Vacant(entry) => {
                    entry.insert(v);
                }
            }
        }
    }

    /// Merges patch constants from another codebase, diagnosing collisions.
    fn merge_patch_constants(&mut self, incoming: impl IntoIterator<Item = (Word, ConstantMetadata)>) {
        for (k, v) in incoming {
            match self.patch_constants.entry(k) {
                Entry::Occupied(mut entry) => {
                    let diagnostic = duplicate_patch_constant_diagnostic(entry.get(), &v);
                    entry.get_mut().issues.push(diagnostic);
                }
                Entry::Vacant(entry) => {
                    entry.insert(v);
                }
            }
        }
    }

    /// Moves every scanned entry of this per-file partial into the patch maps.
    ///
    /// Called on a per-file partial right after `scan_program` when the file is a
    /// [`FileType::Patch`]. Symbols and descendants from a patch partial are dropped — the
    /// FQCN belongs to whichever non-patch source originally declared it (or it's an orphan
    /// which `apply_patches_pass` will diagnose later).
    pub fn convert_partial_to_patch(&mut self) {
        for (k, v) in std::mem::take(&mut self.class_likes) {
            self.patch_class_likes.insert(k, v);
        }

        for (k, v) in std::mem::take(&mut self.function_likes) {
            self.patch_function_likes.insert(k, v);
        }

        for (k, v) in std::mem::take(&mut self.constants) {
            self.patch_constants.insert(k, v);
        }

        self.symbols = Symbols::new();
        self.class_like_aliases.clear();
        self.class_like_alias_declarations.clear();
        self.class_like_aliases_dirty = false;
        self.all_class_like_descendants.clear();
        self.direct_classlike_descendants.clear();
    }

    /// Folds every entry in the `patch_*` maps into the matching vendor / built-in entry,
    /// attaching validation diagnostics to the patch entry's `issues` list.
    ///
    /// At most one patch may target a given symbol, so each entry is applied directly to its
    /// target. A patch whose target is user-defined is inert (user definitions win); a patch
    /// with no matching target is diagnosed as an orphan.
    ///
    /// Must be called after all partials have been merged so the slots patches target are
    /// present.
    pub fn apply_patches_pass(&mut self) {
        reset_patch_methods(self);
        // `(class, method)` slots where a patch overrides a method inherited from an ancestor.
        // No function-like exists at these keys yet, so the function loop below materializes
        // them from the patch's own scanned declaration rather than treating them as orphans.
        let mut inherited_overrides: HashSet<(Word, Word)> = HashSet::default();
        let mut inherited_methods = collect_inherited_patch_methods(self);
        let mut applied_classes = Vec::new();

        let class_keys: Vec<Word> = self.patch_class_likes.keys().copied().collect();
        for fqcn in class_keys {
            let Some(target) = self.class_likes.get(&fqcn) else {
                if let Some(p) = self.patch_class_likes.get_mut(&fqcn) {
                    let diag = orphan_patch_class_diagnostic(p);
                    p.issues.push(diag);
                }
                continue;
            };
            // User-defined targets win; the patch entry is inert. Leave any scan-time issues
            // on it intact — they still belong to the patch source.
            if target.flags.is_user_defined() {
                continue;
            }

            let mut working = target.clone();
            let inherited = inherited_methods.remove(&fqcn).unwrap_or_default();
            inherited_overrides.extend(inherited.iter().map(|method| (fqcn, *method)));
            let constructor_name = word("__construct");
            let patch_declares_constructor = self.patch_class_likes[&fqcn].methods.contains(&constructor_name);
            if let Some(patch_entry) = self.patch_class_likes.get_mut(&fqcn)
                && working.apply_patch(patch_entry, &inherited)
            {
                applied_classes.push(fqcn);
            }
            if working.flags.has_consistent_constructor()
                && !patch_declares_constructor
                && !inherited.contains(&constructor_name)
                && let Some(constructor) = working.add_implicit_constructor()
            {
                self.function_likes.entry((fqcn, constructor_name)).or_insert_with(|| Box::new(constructor));
            }
            self.class_likes.insert(fqcn, working);
        }

        propagate_inherited_docblock_flags(self, applied_classes);

        let func_keys: Vec<(Word, Word)> = self.patch_function_likes.keys().copied().collect();
        for key in &func_keys {
            let Some(target) = self.function_likes.get(key) else { continue };
            if target.flags.is_user_defined() {
                continue;
            }

            let mut working = target.clone();
            if let Some(patch_entry) = self.patch_function_likes.get_mut(key) {
                working.apply_patch(patch_entry);
            }
            self.function_likes.insert(*key, working);
        }

        let inherited_keys: Vec<_> = func_keys
            .iter()
            .copied()
            .filter(|key| inherited_overrides.contains(key) && !self.function_likes.contains_key(key))
            .map(|(class, method)| MethodIdentifier::new(class, method))
            .collect();

        for inherited in resolve_inherited_patch_methods(self, inherited_keys) {
            let key = inherited.target.get_key();
            let Some(patch) = self.patch_function_likes.get(&key) else { continue };
            let mut materialized = patch.clone();
            if let Some(inherited_flags) = inherited
                .source
                .and_then(|source| self.function_likes.get(&source.get_key()))
                .map(|source| source.flags)
            {
                let patch_origin_flag = materialized.flags & MetadataFlags::PATCH;
                materialized.flags = inherited_flags | patch_origin_flag;
                materialized.flags.remove(MetadataFlags::POPULATED);
                merge_explicit_docblock_flags(
                    &mut materialized.flags,
                    patch.flags,
                    patch.explicit_docblock_flags,
                    PATCHABLE_FUNCTION_DOCBLOCK_FLAGS,
                );
            }
            self.function_likes.insert(key, materialized);
        }

        for key in func_keys {
            if self.function_likes.contains_key(&key) {
                continue;
            }
            if !key.0.is_empty() {
                if self.class_likes.get(&key.0).is_some_and(|class| class.pseudo_methods.contains(&key.1))
                    && let Some(patch) = self.patch_function_likes.get(&key)
                {
                    let mut materialized = patch.clone();
                    materialized.flags |= MetadataFlags::PATCH;
                    self.function_likes.insert(key, materialized);
                }
                continue;
            }
            if let Some(patch) = self.patch_function_likes.get_mut(&key) {
                let diag = orphan_patch_function_diagnostic(patch);
                patch.issues.push(diag);
            }
        }

        let const_keys: Vec<Word> = self.patch_constants.keys().copied().collect();
        for fqcn in const_keys {
            let Some(target) = self.constants.get(&fqcn) else {
                if let Some(p) = self.patch_constants.get_mut(&fqcn) {
                    let diag = orphan_patch_constant_diagnostic(p);
                    p.issues.push(diag);
                }
                continue;
            };
            if target.flags.is_user_defined() {
                continue;
            }

            let mut working = target.clone();
            if let Some(patch_entry) = self.patch_constants.get(&fqcn) {
                working.apply_patch(patch_entry);
            }
            self.constants.insert(fqcn, working);
        }
    }

    /// Extracts only the keys that this per-file metadata currently "owns" in the given
    /// merged codebase; i.e. keys whose span in `merged` matches this metadata's span.
    ///
    /// This is what you want for incremental fingerprints. [`extract_keys`](Self::extract_keys)
    /// captures *every* key the scan produced, including ones that lost the tiebreak in
    /// [`extend`](Self::extend) / [`extend_ref`](Self::extend_ref) when another file defined
    /// the same FQN. Using `extract_keys` as a removal fingerprint then causes a nasty
    /// cross-file bug: touching file *B* can remove an entry that file *A* actually owns,
    /// because [`remove_entries_by_keys`](Self::remove_entries_by_keys) deletes by FQN
    /// without checking who the current owner is. The analyzer then reports a spurious
    /// "duplicate definition" when it walks *A* and finds *B*'s span in the codebase.
    ///
    /// By only recording the keys whose spans still match *this* metadata, removing the
    /// fingerprint later becomes a safe no-op when another file won the merge. The
    /// removal only drops the entries this file genuinely put into the merged codebase.
    #[must_use]
    pub fn extract_owned_keys(&self, merged: &CodebaseMetadata) -> CodebaseEntryKeys {
        let class_like_names = self
            .class_likes
            .iter()
            .filter(|(name, meta)| merged.class_likes.get(*name).is_some_and(|m| m.span == meta.span))
            .map(|(name, _)| *name)
            .collect();

        let class_like_aliases = self
            .class_like_alias_declarations
            .iter()
            .filter(|(name, (_, span, _))| {
                merged.class_like_alias_declarations.get(*name).is_some_and(|(_, merged_span, _)| merged_span == span)
            })
            .map(|(alias, (target, span, _))| (*alias, *target, *span))
            .collect();

        let function_like_keys = self
            .function_likes
            .iter()
            .filter(|(key, meta)| merged.function_likes.get(*key).is_some_and(|m| m.span == meta.span))
            .map(|(key, _)| *key)
            .collect();

        let constant_names = self
            .constants
            .iter()
            .filter(|(name, meta)| merged.constants.get(*name).is_some_and(|m| m.span == meta.span))
            .map(|(name, _)| *name)
            .collect();

        // A file signature is always owned by its file (there is at most one per file).
        let file_ids = self.file_signatures.keys().copied().collect();

        CodebaseEntryKeys { class_like_names, class_like_aliases, function_like_keys, constant_names, file_ids }
    }

    /// Removes entries whose keys match the given [`CodebaseEntryKeys`].
    ///
    /// This is the lightweight equivalent of [`remove_entries_of()`] — it performs the
    /// same removals but from a compact key set instead of a full `CodebaseMetadata` reference.
    pub fn remove_entries_by_keys(&mut self, keys: &CodebaseEntryKeys) {
        if !keys.class_like_names.is_empty() && !self.class_like_alias_declarations.is_empty() {
            self.class_like_aliases_dirty = true;
        }

        for k in &keys.class_like_names {
            self.class_likes.remove(k);
            self.symbols.remove(*k);
        }

        for (alias, _, _) in &keys.class_like_aliases {
            self.class_like_alias_declarations.remove(alias);
            self.class_like_aliases_dirty = true;
        }

        for k in &keys.function_like_keys {
            self.function_likes.remove(k);
        }

        for k in &keys.constant_names {
            self.constants.remove(k);
        }

        for k in &keys.file_ids {
            self.file_signatures.remove(k);
        }

        // Drop any patch entry that originated from a file signature we just removed; a patch
        // entry's originating file is recorded on its span.
        let removed_files: HashSet<FileId> = keys.file_ids.iter().copied().collect();
        self.patch_class_likes.retain(|_, m| !removed_files.contains(&m.span.file_id));
        self.patch_function_likes.retain(|_, m| !removed_files.contains(&m.span.file_id));
        self.patch_constants.retain(|_, m| !removed_files.contains(&m.span.file_id));
    }

    /// Takes all issues from the codebase metadata.
    pub fn take_issues(&mut self, user_defined: bool) -> IssueCollection {
        let mut issues = IssueCollection::new();

        for meta in self.class_likes.values_mut() {
            if user_defined && !meta.flags.is_user_defined() {
                continue;
            }
            issues.extend(meta.take_issues());
        }

        take_function_like_issues(&mut self.function_likes, user_defined, &mut issues);

        for meta in self.constants.values_mut() {
            if user_defined && !meta.flags.is_user_defined() {
                continue;
            }
            issues.extend(meta.take_issues());
        }

        // Patches are user-authored, so their issues are always reported regardless of the
        // `user_defined` filter. They live in their own maps and never appear in the regular
        // class_likes/function_likes/constants iteration above.
        for meta in self.patch_class_likes.values_mut() {
            issues.extend(meta.take_issues());
        }

        take_function_like_issues(&mut self.patch_function_likes, false, &mut issues);

        for meta in self.patch_constants.values_mut() {
            issues.extend(meta.take_issues());
        }

        issues
    }

    /// Gets all file IDs that have signatures in this metadata.
    ///
    /// This is a helper method for incremental analysis to iterate over all files.
    #[must_use]
    pub fn get_all_file_ids(&self) -> Vec<FileId> {
        self.file_signatures.keys().copied().collect()
    }
}

fn duplicate_patch_class_diagnostic(kept: &ClassLikeMetadata, dropped: &ClassLikeMetadata) -> Issue {
    Issue::error(format!(
        "Multiple patches target `{}`; at most one patch may target a given symbol.",
        kept.original_name
    ))
    .with_code(ScanningIssueKind::PatchDuplicateTarget)
    .with_annotation(Annotation::primary(dropped.span).with_message("Duplicate patch for this symbol."))
    .with_annotation(Annotation::secondary(kept.span).with_message("Already patched here."))
    .with_help("Merge the conflicting declarations into a single patch, or remove all but one.")
}

fn duplicate_patch_function_diagnostic(kept: &FunctionLikeMetadata, dropped: &FunctionLikeMetadata) -> Issue {
    Issue::error(format!(
        "Multiple patches target function `{}`; at most one patch may target a given symbol.",
        kept.name
    ))
    .with_code(ScanningIssueKind::PatchDuplicateTarget)
    .with_annotation(Annotation::primary(dropped.span).with_message("Duplicate patch for this function."))
    .with_annotation(Annotation::secondary(kept.span).with_message("Already patched here."))
    .with_help("Merge the conflicting declarations into a single patch, or remove all but one.")
}

fn duplicate_patch_constant_diagnostic(kept: &ConstantMetadata, dropped: &ConstantMetadata) -> Issue {
    Issue::error(format!(
        "Multiple patches target constant `{}`; at most one patch may target a given symbol.",
        kept.name
    ))
    .with_code(ScanningIssueKind::PatchDuplicateTarget)
    .with_annotation(Annotation::primary(dropped.span).with_message("Duplicate patch for this constant."))
    .with_annotation(Annotation::secondary(kept.span).with_message("Already patched here."))
    .with_help("Merge the conflicting declarations into a single patch, or remove all but one.")
}

fn orphan_patch_class_diagnostic(meta: &ClassLikeMetadata) -> Issue {
    Issue::error(format!(
        "Patch declares `{}` but no vendored or built-in definition exists to patch.",
        meta.original_name,
    ))
    .with_code(ScanningIssueKind::PatchIntroducesNewSymbol)
    .with_annotation(Annotation::primary(meta.span))
    .with_help(
        "The patch may be misnamed or out-of-date relative to the vendored or built-in definition; \
         check the symbol name and verify the patch still matches the upstream source.",
    )
}

fn orphan_patch_function_diagnostic(meta: &FunctionLikeMetadata) -> Issue {
    Issue::error(format!(
        "Patch declares function `{}` but no vendored or built-in definition exists to patch.",
        meta.name,
    ))
    .with_code(ScanningIssueKind::PatchIntroducesNewSymbol)
    .with_annotation(Annotation::primary(meta.span))
    .with_help(
        "The patch may be misnamed or out-of-date relative to the vendored or built-in definition; \
         check the function name and verify the patch still matches the upstream source.",
    )
}

fn orphan_patch_constant_diagnostic(meta: &ConstantMetadata) -> Issue {
    Issue::error(format!(
        "Patch declares constant `{}` but no vendored or built-in definition exists to patch.",
        meta.name,
    ))
    .with_code(ScanningIssueKind::PatchIntroducesNewSymbol)
    .with_annotation(Annotation::primary(meta.span))
    .with_help(
        "The patch may be misnamed or out-of-date relative to the vendored or built-in definition; \
         check the constant name and verify the patch still matches the upstream source.",
    )
}

fn take_function_like_issues(
    function_likes: &mut HashMap<(Word, Word), Box<FunctionLikeMetadata>>,
    user_defined: bool,
    issues: &mut IssueCollection,
) {
    let mut reported: Vec<_> = function_likes
        .iter_mut()
        .filter(|(_, meta)| !meta.issues.is_empty() && (!user_defined || meta.flags.is_user_defined()))
        .collect();

    reported.sort_unstable_by_key(|(id, meta)| (meta.span, **id));

    for (_, meta) in reported {
        issues.extend(meta.take_issues());
    }
}

/// A patch flag on `existing` marks an entry an earlier patch run added where nothing was declared.
fn should_replace_function_like(existing: &FunctionLikeMetadata, new: &FunctionLikeMetadata) -> bool {
    existing.flags.is_patch() || should_replace_metadata(existing.flags, existing.span, new.flags, new.span)
}

fn merge_function_likes(
    target: &mut HashMap<(Word, Word), Box<FunctionLikeMetadata>>,
    incoming: HashMap<(Word, Word), Box<FunctionLikeMetadata>>,
) {
    for (key, mut metadata) in incoming {
        match target.entry(key) {
            Entry::Occupied(mut entry) => {
                if should_replace_function_like(entry.get(), &metadata) {
                    metadata.version_constraint.merge(entry.get().version_constraint.clone());
                    entry.insert(metadata);
                } else {
                    entry.get_mut().version_constraint.merge(metadata.version_constraint);
                }
            }
            Entry::Vacant(entry) => {
                entry.insert(metadata);
            }
        }
    }
}

/// Determines which metadata value to keep when merging duplicates.
///
/// Priority:
///   1. user-defined > patch > external > built-in > other.
///   2. non-polyfill > polyfill — tools like rector/phpstan/psalm ship
///      skeleton stubs gated by `if (!class_exists('X'))` that should never
///      shadow a concrete definition.
///   3. smaller span wins as a deterministic tie-breaker.
///
/// Returns `true` if the new value should replace the existing one.
fn combine_defined_constant_types(existing: &ConstantMetadata, new: &ConstantMetadata) -> Option<TUnion> {
    if existing.flags.is_built_in() || new.flags.is_built_in() {
        return None;
    }

    let (Some(existing_type), Some(new_type)) = (&existing.inferred_type, &new.inferred_type) else {
        return None;
    };

    let missing: Vec<TAtomic> =
        new_type.types.iter().filter(|atomic| !existing_type.types.contains(atomic)).cloned().collect();
    if missing.is_empty() {
        return None;
    }

    let mut types = existing_type.types.to_vec();
    types.extend(missing);

    Some(TUnion::from_vec(types))
}

fn should_replace_metadata(
    existing_flags: MetadataFlags,
    existing_span: Span,
    new_flags: MetadataFlags,
    new_span: Span,
) -> bool {
    let new_is_user_defined = new_flags.is_user_defined();
    let existing_is_user_defined = existing_flags.is_user_defined();

    if new_is_user_defined != existing_is_user_defined {
        return new_is_user_defined;
    }

    let new_is_patch = new_flags.is_patch();
    let existing_is_patch = existing_flags.is_patch();

    if new_is_patch != existing_is_patch {
        return new_is_patch;
    }

    let new_is_external = new_flags.is_external();
    let existing_is_external = existing_flags.is_external();

    if new_is_external != existing_is_external {
        return new_is_external;
    }

    let new_is_built_in = new_flags.is_built_in();
    let existing_is_built_in = existing_flags.is_built_in();

    if new_is_built_in != existing_is_built_in {
        return new_is_built_in;
    }

    let new_is_polyfill = new_flags.is_polyfill();
    let existing_is_polyfill = existing_flags.is_polyfill();

    if new_is_polyfill != existing_is_polyfill {
        return !new_is_polyfill;
    }

    new_span < existing_span
}

#[cfg(test)]
mod should_replace_metadata_tests {
    use super::*;

    #[test]
    fn constants_defined_with_different_values_keep_every_value() {
        let name = mago_word::word("MY_DEBUG");
        let mut first = CodebaseMetadata::new();
        let mut true_constant = ConstantMetadata::new(name, Span::zero(), MetadataFlags::USER_DEFINED);
        true_constant.inferred_type = Some(crate::ttype::get_true());
        first.constants.insert(name, true_constant);

        let mut second = CodebaseMetadata::new();
        let mut false_constant = ConstantMetadata::new(name, Span::zero(), MetadataFlags::USER_DEFINED);
        false_constant.inferred_type = Some(crate::ttype::get_false());
        second.constants.insert(name, false_constant);

        first.extend(second);

        let constant_types = first.constants[&name].inferred_type.as_ref().map(|union| union.types.to_vec());
        assert!(constant_types.as_ref().is_some_and(|types| types.iter().any(TAtomic::is_true)));
        assert!(constant_types.is_some_and(|types| types.iter().any(TAtomic::is_false)));
    }

    #[test]
    fn replacing_file_signatures_keeps_map_capacity() {
        let mut codebase = CodebaseMetadata::new();
        codebase.file_signatures.reserve(3);
        let capacity = codebase.file_signatures.capacity();
        for index in 0..capacity {
            codebase.set_file_signature(FileId::new(format!("{index}.php").as_bytes()), FileSignature::default());
        }

        let file_id = FileId::new(b"0.php");

        for hash in 1..=3 {
            let mut incoming = CodebaseMetadata::new();
            incoming.set_file_signature(file_id, FileSignature { hash, ..FileSignature::default() });
            codebase.extend(incoming);
            assert_eq!(codebase.file_signatures.len(), capacity);
            assert_eq!(codebase.file_signatures.capacity(), capacity);
            assert_eq!(codebase.file_signatures[&file_id].hash, hash);
        }
    }

    #[test]
    fn non_polyfill_replaces_polyfill() {
        let polyfill = MetadataFlags::POLYFILL;
        let real = MetadataFlags::empty();
        assert!(should_replace_metadata(polyfill, Span::dummy(0, 100), real, Span::dummy(0, 100)));
        assert!(!should_replace_metadata(real, Span::dummy(0, 100), polyfill, Span::dummy(0, 100)));
    }

    #[test]
    fn polyfill_does_not_replace_non_polyfill_even_with_smaller_span() {
        let real = MetadataFlags::empty();
        let polyfill = MetadataFlags::POLYFILL;
        assert!(!should_replace_metadata(real, Span::dummy(500, 600), polyfill, Span::dummy(0, 10)));
    }

    #[test]
    fn user_defined_beats_polyfill_flag() {
        let polyfill_user = MetadataFlags::POLYFILL | MetadataFlags::USER_DEFINED;
        let plain = MetadataFlags::empty();
        assert!(!should_replace_metadata(polyfill_user, Span::dummy(0, 10), plain, Span::dummy(0, 10)));
        assert!(should_replace_metadata(plain, Span::dummy(0, 10), polyfill_user, Span::dummy(0, 10)));
    }

    #[test]
    fn two_user_defined_fall_through_to_polyfill_check() {
        let a = MetadataFlags::POLYFILL | MetadataFlags::USER_DEFINED;
        let b = MetadataFlags::USER_DEFINED;
        assert!(should_replace_metadata(a, Span::dummy(0, 10), b, Span::dummy(0, 10)));
        assert!(!should_replace_metadata(b, Span::dummy(0, 10), a, Span::dummy(0, 10)));
    }

    #[test]
    fn two_non_polyfills_fall_through_to_priority_rules() {
        let user = MetadataFlags::USER_DEFINED;
        let builtin = MetadataFlags::BUILTIN;
        assert!(!should_replace_metadata(user, Span::dummy(0, 10), builtin, Span::dummy(0, 10)));
        assert!(should_replace_metadata(builtin, Span::dummy(0, 10), user, Span::dummy(0, 10)));
    }

    #[test]
    fn patch_beats_vendored() {
        let vendored = MetadataFlags::empty();
        let patch = MetadataFlags::PATCH;
        assert!(should_replace_metadata(vendored, Span::dummy(0, 100), patch, Span::dummy(0, 100)));
        assert!(!should_replace_metadata(patch, Span::dummy(0, 100), vendored, Span::dummy(0, 100)));
    }

    #[test]
    fn patch_beats_builtin() {
        let builtin = MetadataFlags::BUILTIN;
        let patch = MetadataFlags::PATCH;
        assert!(should_replace_metadata(builtin, Span::dummy(0, 100), patch, Span::dummy(0, 100)));
        assert!(!should_replace_metadata(patch, Span::dummy(0, 100), builtin, Span::dummy(0, 100)));
    }

    #[test]
    fn external_beats_builtin_and_vendored() {
        let external = MetadataFlags::EXTERNAL;
        let builtin = MetadataFlags::BUILTIN;
        let vendored = MetadataFlags::empty();

        assert!(should_replace_metadata(builtin, Span::dummy(0, 100), external, Span::dummy(500, 600)));
        assert!(!should_replace_metadata(external, Span::dummy(500, 600), builtin, Span::dummy(0, 100)));
        assert!(should_replace_metadata(vendored, Span::dummy(0, 100), external, Span::dummy(500, 600)));
        assert!(!should_replace_metadata(external, Span::dummy(500, 600), vendored, Span::dummy(0, 100)));
    }

    #[test]
    fn patch_and_user_defined_beat_external() {
        let external = MetadataFlags::EXTERNAL;
        let patch = MetadataFlags::PATCH;
        let user = MetadataFlags::USER_DEFINED;

        assert!(should_replace_metadata(external, Span::dummy(0, 100), patch, Span::dummy(500, 600)));
        assert!(!should_replace_metadata(patch, Span::dummy(500, 600), external, Span::dummy(0, 100)));
        assert!(should_replace_metadata(external, Span::dummy(0, 100), user, Span::dummy(500, 600)));
        assert!(!should_replace_metadata(user, Span::dummy(500, 600), external, Span::dummy(0, 100)));
    }

    #[test]
    fn user_defined_beats_patch() {
        let user = MetadataFlags::USER_DEFINED;
        let patch = MetadataFlags::PATCH;
        assert!(!should_replace_metadata(user, Span::dummy(0, 100), patch, Span::dummy(0, 100)));
        assert!(should_replace_metadata(patch, Span::dummy(0, 100), user, Span::dummy(0, 100)));
    }

    #[test]
    fn patch_does_not_beat_user_defined_even_with_smaller_span() {
        let user = MetadataFlags::USER_DEFINED;
        let patch = MetadataFlags::PATCH;
        assert!(!should_replace_metadata(user, Span::dummy(500, 600), patch, Span::dummy(0, 10)));
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn patch_function_like_leaves_vendor_owning_slot() {
        // Patches may only refine types and supported flags on an existing function-like; they
        // must never become the slot owner. The non-patch source's span/file id stay put so that
        // `extract_owned_keys` records vendor-as-owner — otherwise the patch's entry would
        // outlive a vendor deletion in incremental mode (orphan function-like bug).
        use crate::metadata::function_like::FunctionLikeKind;

        let name = word("foo");
        let key = (empty_word(), name);
        let vendor_span = Span::dummy(0, 100);
        let patch_span = Span::dummy(500, 600);

        let vendor =
            FunctionLikeMetadata::new(FunctionLikeKind::Function, name, name, vendor_span, MetadataFlags::empty());
        let mut codebase = CodebaseMetadata::new();
        codebase.function_likes.insert(key, Box::new(vendor));

        let patch = FunctionLikeMetadata::new(FunctionLikeKind::Function, name, name, patch_span, MetadataFlags::PATCH);
        codebase.patch_function_likes.insert(key, Box::new(patch));

        codebase.apply_patches_pass();

        let merged = codebase.function_likes.get(&key).expect("function-like must remain after patch");
        assert_eq!(merged.span, vendor_span, "patch must not move the slot's span");
        assert!(!merged.flags.is_patch(), "patch must not flip the slot's flags");
    }

    #[test]
    fn patch_does_not_apply_to_user_defined_class() {
        let class_name = word("MyClass");
        let method_existing = word("doIt");

        let mut user_class =
            ClassLikeMetadata::new(class_name, class_name, Span::dummy(0, 100), None, MetadataFlags::USER_DEFINED);
        user_class.methods.insert(method_existing);

        let mut codebase = CodebaseMetadata::new();
        codebase.class_likes.insert(class_name, Box::new(user_class));

        let mut patch_class =
            ClassLikeMetadata::new(class_name, class_name, Span::dummy(0, 50), None, MetadataFlags::PATCH);
        let method_new = word("patchedMethod");
        patch_class.methods.insert(method_new);

        codebase.patch_class_likes.insert(class_name, Box::new(patch_class));

        codebase.apply_patches_pass();

        let class = &codebase.class_likes[&class_name];
        // Patch must not apply to a user-defined class.
        assert!(!class.methods.contains(&method_new));
        // User-defined class must be preserved intact.
        assert!(class.methods.contains(&method_existing));
        assert!(class.flags.is_user_defined());
        // No issues should be emitted.
        assert!(class.issues.is_empty());
    }
}
