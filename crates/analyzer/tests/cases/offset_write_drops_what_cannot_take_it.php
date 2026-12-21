<?php

declare(strict_types=1);

final class OffsetWriteMarkup
{
}

/**
 * @param array<array-key, mixed> $_value
 */
function offset_write_takes_array(array $_value): void
{
}

/**
 * @param array{x: object{a: int}|array{n: int}} $w
 * @param non-empty-string $key
 */
function offset_write_nested_object_shape(array $w, string $key): void
{
    // @mago-expect analysis:possibly-invalid-array-access
    $w['x'][$key] = 2;
    offset_write_takes_array($w['x']);
}

/**
 * @param array{x: OffsetWriteMarkup|array{n: int}} $w
 * @param non-empty-string $key
 */
function offset_write_nested_class(array $w, string $key): void
{
    // @mago-expect analysis:invalid-array-access
    $w['x'][$key] = 2;
    offset_write_takes_array($w['x']);
}

/**
 * @param array{x: false|array{n: int}} $w
 * @param non-empty-string $key
 */
function offset_write_nested_false(array $w, string $key): void
{
    // @mago-expect analysis:possibly-false-array-access
    $w['x'][$key] = 2;
    offset_write_takes_array($w['x']);
}

/**
 * @param array{x: int|array{n: int}} $w
 * @param non-empty-string $key
 */
function offset_write_nested_int(array $w, string $key): void
{
    // @mago-expect analysis:possibly-invalid-array-access
    $w['x'][$key] = 2;
    offset_write_takes_array($w['x']);
}

/**
 * @param non-empty-string $key
 */
function offset_write_class(OffsetWriteMarkup|array $x, string $key): void
{
    // @mago-expect analysis:invalid-array-access
    $x[$key] = 2;
    offset_write_takes_array($x);
}

/**
 * @template M of OffsetWriteMarkup
 *
 * @param array{x: M|array{n: int}} $w
 * @param non-empty-string $key
 */
function offset_write_nested_template(array $w, string $key): void
{
    // @mago-expect analysis:invalid-array-access
    $w['x'][$key] = 2;
    offset_write_takes_array($w['x']);
}

/**
 * @param array{x: ArrayObject<string, int>|array{n: int}} $w
 * @param non-empty-string $key
 *
 * @return ArrayObject<string, int>|array<string, int>
 */
function offset_write_nested_array_access(array $w, string $key): ArrayObject|array
{
    $w['x'][$key] = 2;

    return $w['x'];
}
