<?php

declare(strict_types=1);

function int_equals_non_numeric_string(int $value): bool
{
    return $value == 'a'; // @mago-expect analysis:redundant-comparison
}

function non_numeric_string_equals_int(int $value): bool
{
    return 'a' == $value; // @mago-expect analysis:redundant-comparison
}

function int_not_equals_non_numeric_string(int $value): string
{
    // @mago-expect analysis:redundant-comparison,redundant-condition
    if ($value != 'a') {
        return 'always';
    }

    return 'never';
}

function nullable_int_equals_non_numeric_string(?int $value): bool
{
    return $value === null || $value == 'a'; // @mago-expect analysis:redundant-comparison,redundant-logical-operation
}

function int_equals_numeric_string(int $value): bool
{
    return $value == '5' || $value == ' 6 ' || $value == '7.0';
}

function int_equals_leading_numeric_string(int $value): bool
{
    return $value == '5 apples'; // @mago-expect analysis:redundant-comparison
}
