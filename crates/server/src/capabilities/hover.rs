use mago_analyzer::artifacts::editor::{EditorFileData, MemberKind};
use mago_bytes::BytesDisplay;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_database::DatabaseReader;
use mago_database::file::{File, FileId};
use mago_span::Span;

use crate::Server;
use crate::domain::Range;
use crate::domain::{HoverEntry, HoverInfo};
use crate::method_presentation::MethodPresentation;
use crate::semantic_index::SymbolKind as NameKind;
use crate::symbol_resolution::keyword_class_at;
use crate::symbol_resolution::members_at;
use crate::symbol_resolution::method_name_span;
use crate::symbol_resolution::methods_at;
use crate::symbol_resolution::parameter_at;
use crate::symbol_resolution::resolved_symbol_name;

mod description;
mod literal;
mod member;
mod parameters;
mod types;

impl Server {
    pub fn get_context(&mut self, file_id: FileId, offset: u32) -> Option<HoverInfo> {
        let file = self.database().get(&file_id).ok()?;
        if let Some(editor) = self.editor_file(file_id)
            && let Some(hover) = method_reference_hover(self, &file, &editor, offset)
                .or_else(|| member_reference_hover(self, &editor, offset))
        {
            return Some(hover);
        }
        if let Some(hover) = declaration_hover(self, file_id, offset) {
            return Some(hover);
        }
        let analysis = self.file_analysis_for(file_id)?;
        let parameter = parameter_at(self.codebase(), &file, analysis.semantic(), offset);
        if let Some((parameter, owner)) = parameter
            && Range::from(parameter.name_span).contains(offset)
        {
            return Some(HoverInfo {
                entries: vec![description::parameter(self, parameter, owner)],
                range: Range::from(parameter.name_span),
            });
        }
        if let Some(editor) = self.editor_file(file_id)
            && let Some((span, union)) = editor.variable_types.at_offset(offset)
            && let Some(name) = file.contents.get(span.0 as usize..span.1 as usize)
        {
            if name == b"$this" && analysis.semantic().scope_at(offset).is_some_and(|scope| scope.is_static) {
                return None;
            }
            let mut entry = description::variable(self, name, union);
            if let Some((parameter, owner)) = parameter {
                entry.documentation = crate::documentation::for_parameter(self, owner, parameter.name.0.as_bytes());
            }
            return Some(HoverInfo { entries: vec![entry], range: Range::from(span) });
        }
        let Some(occurrence) = analysis.semantic().at_offset(offset) else {
            let tokens = self.lex(&file);
            if let Some((class, range)) = keyword_class_at(self.codebase(), &file, &analysis, &tokens, offset) {
                return Some(HoverInfo { entries: vec![description::class_like(self, class)], range });
            }

            if let Some((name, range)) = crate::capabilities::rename::phpdoc_class_at(self, file.id, offset) {
                let entry = description::class_like(self, self.codebase().get_class_like(name.as_bytes())?);
                return Some(HoverInfo { entries: vec![entry], range });
            }

            return literal::at(self, &file, &analysis, offset).or_else(|| parameters::argument(self, &file, offset));
        };
        let symbol = &analysis.semantic().symbols[occurrence.symbol as usize];
        let name = resolved_symbol_name(self.codebase(), &file.contents, analysis.semantic(), occurrence);
        let entry = match symbol.kind {
            NameKind::ClassLike => description::class_like(self, self.codebase().get_class_like(name)?),
            NameKind::Function => {
                let function = self.codebase().get_function(name)?;
                description::function_like(self, FunctionLikeIdentifier::Function(function.name), function, None)
            }
            NameKind::Constant => member::constant(self, self.codebase().get_constant(name)?),
            NameKind::Variable => parameter.map_or_else(
                || HoverEntry::for_symbol(&symbol.name, format!("${}", BytesDisplay(&symbol.name))),
                |(parameter, owner)| description::parameter(self, parameter, owner),
            ),
            NameKind::Namespace => return None,
        };
        Some(HoverInfo { entries: vec![entry], range: occurrence.range })
    }
}

fn method_reference_hover(server: &mut Server, file: &File, editor: &EditorFileData, offset: u32) -> Option<HoverInfo> {
    let methods = methods_at(editor, offset);
    let mut descriptions = Vec::new();
    for method in methods {
        let presentation = if method.dynamic || method.magic {
            None
        } else {
            file.contents
                .get(method.selector_span.0 as usize..method.selector_span.1 as usize)
                .and_then(|name| server.method_presentation(method.receiver_class, name))
        }
        .or_else(|| {
            MethodPresentation::resolve(
                server.codebase(),
                method.method.get_class_name(),
                method.method.get_method_name().as_bytes(),
            )
        });
        if let Some(metadata) = server.codebase().get_method_by_id(&method.method) {
            let description = description::function_like(server, method.method.into(), metadata, presentation.as_ref());
            if !descriptions.contains(&description) {
                descriptions.push(description);
            }
        }
    }
    if let Some(method) = methods.first()
        && !descriptions.is_empty()
    {
        return Some(HoverInfo { entries: descriptions, range: Range::from(method.selector_span) });
    }
    None
}

fn member_reference_hover(server: &Server, editor: &EditorFileData, offset: u32) -> Option<HoverInfo> {
    let members = members_at(editor, offset);
    let mut descriptions = Vec::new();
    for member in members {
        if let Some(description) = member
            .lookup_class
            .and_then(|class| member::describe(server, class, member.name, member.kind, member.magic))
            && !descriptions.contains(&description)
        {
            descriptions.push(description);
        }
    }
    if let Some(member) = members.first()
        && !descriptions.is_empty()
    {
        return Some(HoverInfo { entries: descriptions, range: Range::from(member.selector_span) });
    }
    None
}

fn declaration_hover(server: &mut Server, file: FileId, offset: u32) -> Option<HoverInfo> {
    let contains = |span: Span| span.file_id == file && span.start.offset <= offset && offset < span.end.offset;
    let hover = |span: Span, entry| HoverInfo { entries: vec![entry], range: Range::from(span) };
    let class = server.class_at(file, offset)?.name;
    let codebase = server.codebase();
    let class = codebase.get_class_like_by_name(class)?;
    for name in &class.methods {
        if let Some(method) = codebase.get_method(class.name.as_bytes(), name.as_bytes())
            && let Some(span) = method_name_span(method).filter(|span| contains(*span))
        {
            let presentation = MethodPresentation::resolve(codebase, class.name, name.as_bytes());
            let key = FunctionLikeIdentifier::Method(class.name, *name);
            return Some(hover(span, description::function_like(server, key, method, presentation.as_ref())));
        }
    }
    for (name, property) in &class.properties {
        if let Some(span) = property.name_span.filter(|span| contains(*span)) {
            return Some(hover(span, member::describe(server, class.name, *name, MemberKind::Property, false)?));
        }
    }
    for constant in class.constants.values() {
        let mut span = constant.span;
        span.end.offset = span.start.offset + constant.name.as_bytes().len() as u32;
        if contains(span) {
            return Some(hover(
                span,
                member::describe(server, class.name, constant.name, MemberKind::ClassConstant, false)?,
            ));
        }
    }
    for (name, case) in &class.enum_cases {
        if contains(case.name_span) {
            return Some(hover(
                case.name_span,
                member::describe(server, class.name, *name, MemberKind::EnumCase, false)?,
            ));
        }
    }
    None
}
