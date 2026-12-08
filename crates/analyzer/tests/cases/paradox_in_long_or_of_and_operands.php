<?php

declare(strict_types=1);

function three_operands(mixed $value, bool $first, bool $second, bool $third): void
{
    if (is_string($value)) {
        return;
    }

    // @mago-expect analysis:paradoxical-condition
    if ((is_string($value) && $first) || (is_string($value) && $second) || (is_string($value) && $third)) {
        echo 1;
    }
}

function four_operands(mixed $value, bool $first, bool $second, bool $third, bool $fourth): void
{
    if (is_int($value)) {
        return;
    }

    // @mago-expect analysis:paradoxical-condition
    if (
        (is_int($value) && $first)
        || (is_int($value) && $second)
        || (is_int($value) && $third)
        || (is_int($value) && $fourth)
    ) {
        echo 1;
    }
}

function reachable(mixed $value, bool $first, bool $second, bool $third): void
{
    if (is_string($value)) {
        return;
    }

    if ((is_int($value) && $first) || (is_int($value) && $second) || (is_int($value) && $third)) {
        echo 1;
    }
}
