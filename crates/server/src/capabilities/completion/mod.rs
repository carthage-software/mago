mod array_keys;
mod context;
mod edit;
mod imports;
mod items;
mod locals;
mod members;
mod named_arguments;
mod native_type_context;
mod native_type_rules;
mod native_types;
mod rank;
mod site;
mod snippets;
mod symbols;

use mago_database::DatabaseReader;
use mago_database::file::FileId;

use crate::Server;
use crate::domain::{CompletionEntry, CompletionList};

use self::site::CompletionSite;

const MAX_RESULTS: usize = 50;
const CANDIDATE_LIMIT: usize = MAX_RESULTS + 1;

impl Server {
    /// A typed space offers only declaration templates unless a name keyword precedes it, and a typed `[` or quote
    /// offers only array keys. The list is incomplete when it was cut or when further typing can widen it.
    pub fn get_completion(&mut self, file_id: FileId, offset: u32, trigger: Option<char>) -> CompletionList {
        let Ok(file) = self.database().get(&file_id) else { return CompletionList::default() };
        let tokens = self.lex(&file);
        if let Some(analysis) = self.file_analysis_for(file_id)
            && let Some(keys) = array_keys::complete(self, &file, &tokens, &analysis, offset)
        {
            return limit(keys);
        }
        if matches!(trigger, Some('[' | '\'' | '"')) {
            return CompletionList::default();
        }
        let after_space = trigger == Some(' ');
        if !site::allows_completion(&tokens, offset) {
            return CompletionList::default();
        }
        if after_space && !site::expects_name(&tokens, offset, self.php_version) {
            return CompletionList {
                is_incomplete: true,
                items: snippets::complete(&tokens, offset, self.php_version),
            };
        }

        let named = named_arguments::complete(self, file_id, &tokens, offset);
        if named.labels_only {
            let mut list = limit(named.items);
            items::document(self, &mut list.items);
            return list;
        }
        let Some(analysis) = self.file_analysis_for(file_id) else { return CompletionList::default() };
        let Some(site) = CompletionSite::resolve(self, &file, &tokens, &analysis, offset) else {
            return CompletionList::default();
        };

        let mut items = site.candidates(self);
        site.apply_edit(&mut items);
        let mut preferred = site.native_types(self);
        preferred.extend(named.items);
        preferred.extend(snippets::complete(&tokens, offset, self.php_version));
        let mut list = prioritize(items, preferred);
        list.is_incomplete |= site.widens_with_typing();
        items::document(self, &mut list.items);
        list
    }
}

fn prioritize(items: Vec<CompletionEntry>, mut preferred: Vec<CompletionEntry>) -> CompletionList {
    if preferred.is_empty() {
        return limit(items);
    }
    preferred.extend(items);
    let mut list = limit(preferred);
    if !list.items[0].preselect || list.items[1..].iter().any(|entry| entry.preselect) {
        for entry in &mut list.items {
            entry.preselect = false;
        }
    }
    list
}

fn limit(mut items: Vec<CompletionEntry>) -> CompletionList {
    let is_incomplete = items.len() > MAX_RESULTS;
    items.truncate(MAX_RESULTS);
    CompletionList { items, is_incomplete }
}
