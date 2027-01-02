use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_hir::ir::IR;
use mago_hir::ir::item::statement::function::Function;
use mago_hir::ir::statement::annotation::VariableBindingAnnotation;
use mago_hir::lower::LowerSettings;
use mago_hir::lower::Lowering;
use mago_hir::walker::MutWalker;
use mago_syntax::parser::parse_file;

#[derive(Default)]
struct Collector {
    bound_variables: Vec<String>,
    annotated_parameters: usize,
}

impl<'arena> MutWalker<'arena, (), (), (), ()> for Collector {
    fn walk_in_variable_binding_annotation(
        &mut self,
        annotation: &VariableBindingAnnotation<'arena>,
        _context: &mut (),
    ) {
        self.bound_variables.push(String::from_utf8_lossy(annotation.variable.name).into_owned());
    }

    fn walk_in_function(&mut self, function: &Function<'arena, (), (), ()>, _context: &mut ()) {
        self.annotated_parameters +=
            function.parameters.items.iter().filter(|parameter| parameter.annotation.is_some()).count();
    }
}

fn collect(code: &str) -> Collector {
    let arena = LocalArena::new();
    let scratch = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"code.php"), Cow::Owned(code.as_bytes().to_vec()));
    let program = parse_file(&scratch, &file);
    let ir: IR<'_, (), (), ()> = Lowering::new(&arena, &scratch, &file, program, LowerSettings::default()).lower();
    drop(scratch);

    let mut collector = Collector::default();
    collector.walk_ir(&ir, &mut ());
    collector
}

#[test]
fn a_var_tag_with_a_path_does_not_bind_its_variable() {
    let collector = collect(
        "<?php
        /**
         * @var Box $box
         * @var string $box->value
         * @var string $row['key']
         */
        echo $box->value . $row['key'];
        ",
    );

    assert_eq!(collector.bound_variables, vec!["$box".to_owned()]);
}

#[test]
fn a_var_tag_with_a_path_does_not_annotate_its_parameter() {
    let collector = collect(
        "<?php
        function f(
            /** @var string $box->value */
            $box,
            /** @var int $number */
            $number,
        ) {}
        ",
    );

    assert_eq!(collector.annotated_parameters, 1);
}
