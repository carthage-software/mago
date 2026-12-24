<?php

declare(strict_types=1);

/**
 * @template TList of list<TValue>
 * @template TValue
 *
 * @param TList $list
 *
 * @return TValue|null
 */
function template_bound_later_first(array $list): mixed
{
    return $list[0] ?? null;
}

/**
 * @template TKey of key-of<TArray>
 * @template TArray of array<string, int>
 *
 * @param TArray $array
 * @param TKey $key
 */
function template_bound_later_key(array $array, string $key): int
{
    return $array[$key];
}

/**
 * @template TValue of TBase
 * @template TBase of object
 */
final class TemplateBoundLaterBox
{
    /** @param TValue $value */
    public function __construct(
        public object $value,
    ) {}
}

function template_bound_later_use(): ?int
{
    $box = new TemplateBoundLaterBox(new stdClass());

    return template_bound_later_first([1, 2]) ?? template_bound_later_key(['a' => 1], 'a') + (int) ($box->value instanceof stdClass);
}
