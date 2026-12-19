<?php

declare(strict_types=1);

/**
 * @param non-empty-string $value
 *
 * @return list<non-empty-string>
 */
function string_transforms_keep_non_empty(string $value): array
{
    return [str_rot13($value), nl2br($value), strrev($value), ucfirst($value), lcfirst($value), ucwords($value), addslashes($value), addcslashes($value, 'a')];
}

/**
 * @param non-falsy-string $value
 *
 * @return list<non-falsy-string>
 */
function string_transforms_keep_non_falsy(string $value): array
{
    return [str_rot13($value), nl2br($value), strrev($value), ucfirst($value), lcfirst($value), ucwords($value), addslashes($value), addcslashes($value, 'a')];
}

/**
 * @return list<string>
 */
function string_transforms_keep_string(string $value): array
{
    return [str_rot13($value), nl2br($value), strrev($value), ucfirst($value)];
}
