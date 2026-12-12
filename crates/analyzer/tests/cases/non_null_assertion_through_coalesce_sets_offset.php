<?php

declare(strict_types=1);

/**
 * @assert-if-true !null $value
 */
function coalesce_offset_filled(mixed $value): bool
{
    return $value !== null;
}

/**
 * @param array{title?: ?string} $content
 */
function coalesce_offset_title(array $content): string
{
    if (coalesce_offset_filled($content['title'] ?? null)) {
        return $content['title'];
    }

    return '';
}
