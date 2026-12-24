<?php

declare(strict_types=1);

/**
 * @param non-empty-string $value
 */
function str_contains_takes_non_empty(string $value): void
{
    echo $value;
}

function str_contains_found(string $text): void
{
    if (str_contains($text, 'x')) {
        str_contains_takes_non_empty($text);
    }

    if (str_starts_with($text, '//')) {
        str_contains_takes_non_empty($text);
    }

    $isComment = str_ends_with($text, '*/');
    if ($isComment) {
        str_contains_takes_non_empty($text);
    }
}

function str_contains_through_coalesce(?string $secret): void
{
    if (!str_starts_with($secret ?? '', 'sk_')) {
        return;
    }

    str_contains_takes_non_empty($secret);
}

function str_contains_not_found(string $text): void
{
    if (!str_contains($text, 'x')) {
        // @mago-expect analysis:possibly-invalid-argument
        str_contains_takes_non_empty($text);
    }
}
