<?php

declare(strict_types=1);

/**
 * @param non-empty-string $value
 */
function string_result_needs_non_empty(string $value): void
{
    echo $value;
}

function string_result_narrowing(string $name, string $code): void
{
    if (trim($name) !== '') {
        string_result_needs_non_empty($name);
    } else {
        // @mago-expect analysis:possibly-invalid-argument
        string_result_needs_non_empty($name);
    }

    if (strtoupper($code) !== '') {
        string_result_needs_non_empty($code);
    }
}

function string_result_repeated_literal_checks(string $value): bool
{
    if (strtolower($value) === 'false') {
        return false;
    }

    if (strtolower($value) === 'true') {
        return true;
    }

    return trim($value) !== '';
}
