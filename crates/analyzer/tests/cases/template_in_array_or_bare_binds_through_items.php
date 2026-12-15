<?php

declare(strict_types=1);

/**
 * @template TKey of array-key
 * @template TValue
 */
final class ArrayOrBareTemplateCollection
{
    /** @param array<TKey, TValue>|TValue $input */
    public function __construct(mixed $input = [])
    {
        unset($input);
    }

    /** @param Closure(TValue, TKey): bool $f */
    public function filter(Closure $f): void
    {
        unset($f);
    }
}

/** @param list<non-empty-string> $list */
function array_or_bare_template_through_constructor(array $list): void
{
    $collection = new ArrayOrBareTemplateCollection($list);
    $collection->filter(fn(string $p): bool => strlen($p) > 3);
}

/**
 * @template TKey of array-key
 * @template TValue
 *
 * @param array<TKey, TValue>|TValue $input
 *
 * @return TValue
 */
function array_or_bare_template_first(mixed $input): mixed
{
    exit((int) is_array($input));
}

/** @param non-empty-string $s */
function array_or_bare_template_takes_non_empty(string $s): void
{
    echo $s;
}

/** @param list<non-empty-string> $list */
function array_or_bare_template_through_function(array $list): void
{
    array_or_bare_template_takes_non_empty(array_or_bare_template_first($list));
    array_or_bare_template_takes_non_empty(array_or_bare_template_first('abc'));
}
