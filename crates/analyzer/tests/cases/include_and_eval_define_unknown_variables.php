<?php

declare(strict_types=1);

function read_before_include(string $file): mixed
{
    // @mago-expect analysis:undefined-variable,mixed-argument
    echo $title;

    include $file;

    // @mago-expect analysis:possibly-undefined-variable
    return $title;
}

function read_after_require(string $file): mixed
{
    require $file;

    // @mago-expect analysis:possibly-undefined-variable
    return $title;
}

function read_after_eval(string $code): mixed
{
    eval($code);

    return $title;
}

function read_in_a_catch(string $file): mixed
{
    try {
        include $file;
    } catch (Exception) {
        // @mago-expect analysis:possibly-undefined-variable
        return $title;
    }

    return null;
}

function read_after_a_branch(string $file, bool $flag): mixed
{
    if ($flag) {
        include $file;
    }

    // @mago-expect analysis:possibly-undefined-variable
    return $title;
}

function read_with_a_fallback(string $file): void
{
    include $file;

    \Mago\confirm($title ?? 1, 'nonnull');
}

/** @param array<string, string> $values */
function read_after_extract_in_a_branch(array $values, bool $flag): mixed
{
    if ($flag) {
        extract($values);
    }

    return $title;
}

/** @param array<string, string> $values */
function read_after_a_write_to_a_dynamic_name(array $values): mixed
{
    foreach ($values as $name => $value) {
        $$name = $value;
    }

    return $title;
}

/** @param array<string, string> $values */
function capture_after_extract(array $values): Closure
{
    extract($values);

    return function () use ($title): mixed {
        return $title;
    };
}

function never_included(): mixed
{
    // @mago-expect analysis:undefined-variable
    return $title;
}
