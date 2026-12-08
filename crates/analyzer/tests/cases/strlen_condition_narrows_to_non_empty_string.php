<?php

declare(strict_types=1);

/**
 * @param non-empty-string $value
 */
function strlen_condition_takes_non_empty(string $value): void
{
    echo $value;
}

function strlen_condition_if(string $value): void
{
    if (strlen($value)) {
        strlen_condition_takes_non_empty($value);
    }
}

function strlen_condition_ternary(string $value): string
{
    return mb_strlen($value) ? $value : 'default';
}

/**
 * @return ''
 */
function strlen_condition_negated(string $value): string
{
    if (!strlen($value)) {
        return $value;
    }

    return '';
}

function strlen_condition_and(string $value, bool $flag): void
{
    if ($flag && strlen($value)) {
        strlen_condition_takes_non_empty($value);
    }
}
