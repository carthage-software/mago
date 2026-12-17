<?php

declare(strict_types=1);

/**
 * @param non-empty-string $value
 *
 * @return non-empty-string
 */
function escape_with_default_flags(string $value): string
{
    return htmlspecialchars($value);
}

/**
 * @param non-empty-string $value
 *
 * @return non-empty-string
 */
function escape_entities_with_substitute(string $value): string
{
    return htmlentities($value, ENT_QUOTES | ENT_SUBSTITUTE);
}

/**
 * @param non-empty-string $value
 *
 * @return non-empty-string
 */
function escape_without_substitute(string $value): string
{
    return htmlspecialchars($value, ENT_QUOTES); // @mago-expect analysis:invalid-return-statement
}

/**
 * @param non-empty-string $value
 *
 * @return non-empty-string
 */
function escape_ignoring_invalid(string $value): string
{
    return htmlspecialchars($value, ENT_QUOTES | ENT_SUBSTITUTE | ENT_IGNORE); // @mago-expect analysis:invalid-return-statement
}
