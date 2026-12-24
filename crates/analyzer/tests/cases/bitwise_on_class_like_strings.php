<?php

declare(strict_types=1);

/**
 * @param interface-string $interface
 * @param enum-string $enum
 * @param class-string $class
 */
function bitwise_on_class_like_strings(string $interface, string $enum, string $class, string $mask): string
{
    return ($interface ^ $mask) . ($enum & $mask) . ($class | $mask);
}
