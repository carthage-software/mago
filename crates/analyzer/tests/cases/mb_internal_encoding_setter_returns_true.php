<?php

declare(strict_types=1);

/**
 * @return true
 */
function mb_internal_encoding_setter_returns_true(): bool
{
    return mb_internal_encoding('UTF-8');
}

function mb_internal_encoding_getter_returns_string(): string
{
    return mb_internal_encoding();
}

/**
 * @return string|true
 */
function mb_internal_encoding_with_nullable_encoding(null|string $encoding): string|bool
{
    return mb_internal_encoding($encoding);
}
