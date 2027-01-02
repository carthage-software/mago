<?php

declare(strict_types=1);

function set_error(?string &$error): void
{
    $error = 'set';
}

/** @return array{a: array{b: null|string}} */
function argument_under_a_missing_variable(): array
{
    // @mago-expect analysis:reference-to-undefined-variable
    set_error($errors['a']['b']);

    return $errors;
}

/** @return array{k: null} */
function reference_under_a_missing_variable(): array
{
    // @mago-expect analysis:reference-to-undefined-variable
    $reference = &$created['k'];

    return $created;
}

function write_two_levels_into_null(): int
{
    $tree = null;
    $tree['a']['b'] = 1;

    return $tree['a']['b'];
}

function reference_to_a_variable_that_may_be_missing(bool $flag): string
{
    if ($flag) {
        $value = ['a' => 1];
    }

    $reference = &$value;

    return $reference === null ? 'null' : 'array';
}

/** @param array<array-key, mixed> $values */
function fill_array(array &$values): void
{
    $values['filled'] = true;
}

function array_parameter_gets_null(): void
{
    // @mago-expect analysis:reference-to-undefined-variable
    // @mago-expect analysis:null-argument
    fill_array($created['a']['b']);
}
