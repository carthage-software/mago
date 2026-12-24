<?php

declare(strict_types=1);

/**
 * @return int<0, 5>
 */
function comparison_write_by_reference(int &$value): int
{
    $value = 100;

    return 5;
}

final class ComparisonWriteHolder
{
    public int $value = 0;
}

/**
 * @return int<min, 4>
 */
function comparison_property_written_by_reference(ComparisonWriteHolder $holder): int
{
    if ($holder->value < comparison_write_by_reference($holder->value)) {
        // @mago-expect analysis:invalid-return-statement
        return $holder->value;
    }

    return 0;
}

/**
 * @return int<0, 5>
 */
function comparison_property_assigned(ComparisonWriteHolder $holder): int
{
    if ($holder->value < ($holder->value = rand(0, 5))) {
        return $holder->value;
    }

    return 0;
}

/**
 * @return int<min, 4>
 */
function comparison_variable_read_after_write(int $value): int
{
    if ($value < comparison_write_by_reference($value)) {
        return $value;
    }

    return 0;
}
