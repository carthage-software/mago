<?php

declare(strict_types=1);

/**
 * @param-out float $second
 */
function unpacked_by_reference_fill(int &$first, string &$second, string $third): void
{
    $first = strlen($third);
    $second = 1.5;
}

function unpacked_by_reference_take_string(string $value): void
{
    echo $value;
}

function unpacked_by_reference_arguments_keep_other_values(): void
{
    $values = [1, 'b', 'c'];
    unpacked_by_reference_fill(...$values);

    // @mago-expect analysis:possibly-invalid-argument
    unpacked_by_reference_take_string($values[2]);
}
