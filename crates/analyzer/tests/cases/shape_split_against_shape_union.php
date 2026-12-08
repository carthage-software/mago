<?php

declare(strict_types=1);

/** @param array{a?: int, b: string}|array{a: int} $value */
function takes_shape(array $value): void
{
    echo count($value);
}

/** @param list{int}|list{int, string} $value */
function takes_list(array $value): void
{
    echo count($value);
}

/** @param array{t: 'a'}|array{t: 'b'} $value */
function takes_tagged(array $value): void
{
    echo count($value);
}

/** @param array{a: int, b?: string}|array{} $value */
function takes_maybe_empty(array $value): void
{
    echo count($value);
}

/**
 * @param array{a: int, b?: string} $shape
 * @param list{int, 1?: string} $list
 * @param array{t: 'a'|'b'} $tagged
 * @param array{a?: int} $maybe
 */
function pass_on(array $shape, array $list, array $tagged, array $maybe): void
{
    takes_shape($shape);
    takes_list($list);
    takes_tagged($tagged);
    takes_maybe_empty($maybe);
}

/** @param array{t: 'a'|'c'} $tagged */
function wrong_tag(array $tagged): void
{
    // @mago-expect analysis:possibly-invalid-argument
    takes_tagged($tagged);
}
