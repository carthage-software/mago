<?php

declare(strict_types=1);

/**
 * @param class-string $_class
 */
function invalid_class_name_take(string $_class): void
{
}

/**
 * @param class-string $class
 */
function invalid_class_name_is_not_class_string(string $class): void
{
    // @mago-expect analysis:redundant-condition-given-docblock-type,docblock-type-contradiction
    if ($class === 'not a class') {
        return;
    }

    if ($class === 'Unknown\Name') {
        return;
    }

    // @mago-expect analysis:invalid-argument
    invalid_class_name_take('not a class');
    invalid_class_name_take('Unknown\Name');
}
