<?php

declare(strict_types=1);

namespace ClassStringAgainstLiteral;

final class Invoice {}

final class Quote {}

/**
 * @param 'ClassStringAgainstLiteral\Invoice'|'ClassStringAgainstLiteral\Quote' $class
 */
function load(string $class): void
{
    echo $class;
}

/**
 * @param 'ClassStringAgainstLiteral\Quote' $class
 */
function load_quote(string $class): void
{
    echo $class;
}

/**
 * @param lowercase-string $name
 */
function take_lowercase(string $name): void
{
    echo $name;
}

/**
 * @param class-string $class
 */
function class_string_against_literal_and_cased_strings(string $class): void
{
    load(Invoice::class);
    // @mago-expect analysis:invalid-argument
    load_quote(Invoice::class);
    // @mago-expect analysis:possibly-invalid-argument
    take_lowercase($class);
}
