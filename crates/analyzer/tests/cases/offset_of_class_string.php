<?php

declare(strict_types=1);

/**
 * @param class-string $class
 *
 * @return non-empty-string
 */
function first_character_of_class_name(string $class): string
{
    return $class[0];
}

/**
 * @param class-string $class
 */
function class_name_without_leading_separator(string $class): string
{
    if ($class[0] === '\\') {
        return substr($class, 1);
    }

    return $class[0];
}
