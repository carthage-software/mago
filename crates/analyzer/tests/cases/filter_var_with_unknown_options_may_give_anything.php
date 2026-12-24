<?php

declare(strict_types=1);

/**
 * @param array{min_range: 1, ...<string, mixed>} $unsealed_options
 */
function filter_var_with_unknown_options_may_give_anything(
    string $value,
    mixed $options,
    array $unsealed_options,
): string {
    // @mago-expect analysis:mixed-assignment
    $from_mixed = filter_var($value, FILTER_VALIDATE_INT, ['options' => $options]);
    if (is_string($from_mixed)) {
        return $from_mixed;
    }

    // @mago-expect analysis:mixed-assignment
    $from_unsealed = filter_var($value, FILTER_VALIDATE_INT, ['options' => $unsealed_options]);
    if (is_string($from_unsealed)) {
        return $from_unsealed;
    }

    return '';
}

/**
 * @return int<1, max>|false
 */
function filter_var_with_known_options_keeps_its_type(string $value): int|false
{
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => 1]]);
}
