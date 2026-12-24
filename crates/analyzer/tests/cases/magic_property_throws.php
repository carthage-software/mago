<?php

declare(strict_types=1);

final class MagicPropertyThrowsBox
{
    /**
     * @throws RuntimeException
     */
    public function __get(string $name): string
    {
        throw new RuntimeException($name);
    }

    public function __isset(string $name): bool
    {
        return $name === '';
    }

    /**
     * @throws InvalidArgumentException
     */
    public function __set(string $name, string $value): void
    {
        throw new InvalidArgumentException($name . $value);
    }
}

/**
 * @throws RuntimeException
 */
function magic_property_get_throws(MagicPropertyThrowsBox $box): string
{
    return $box->name;
}

/**
 * @throws InvalidArgumentException
 */
function magic_property_set_throws(MagicPropertyThrowsBox $box): void
{
    $box->name = 'value';
}

function magic_property_isset_does_not_call_get(MagicPropertyThrowsBox $box): bool
{
    return isset($box->name);
}
