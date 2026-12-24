<?php

declare(strict_types=1);

/**
 * @param array{a?: array{t: int}} $values
 *
 * @return array{a: array{t?: int, y: 2}}
 */
function nested_write_under_optional_item(array $values): array
{
    $values['a']['y'] = 2;

    return $values;
}

/**
 * @param array{a?: array{b: array{t: int}}} $values
 *
 * @return array{a: array{b: array{t?: int, y: 2}}}
 */
function nested_write_under_optional_item_deep(array $values): array
{
    $values['a']['b']['y'] = 2;

    return $values;
}

/**
 * @param array{a?: array{t: int}} $values
 */
function nested_write_under_optional_item_read(array $values): ?int
{
    $values['a']['y'] = 2;

    // @mago-expect analysis:possibly-undefined-string-array-index
    return $values['a']['t'];
}

/**
 * @param array{a: array{t: int}} $values
 *
 * @return array{a: array{t: int, y: 2}}
 */
function nested_write_under_required_item(array $values): array
{
    $values['a']['y'] = 2;

    return $values;
}
