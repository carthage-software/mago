<?php

declare(strict_types=1);

interface Retryable extends \Throwable
{
}

interface Named
{
    public string $name {
        /** @throws \RuntimeException&Retryable */
        get;
    }
}

/** @throws \RuntimeException */
function declares_the_class(Named $named): string
{
    return $named->name;
}

/** @throws Retryable */
function declares_the_interface(Named $named): string
{
    return $named->name;
}

/** @throws void */
function catches_one_part(Named $named): string
{
    try {
        return $named->name;
    } catch (Retryable) {
        return '';
    }
}

/** @throws void */
function declares_nothing(Named $named): string
{
    return $named->name; // @mago-expect analysis:unhandled-thrown-type
}
