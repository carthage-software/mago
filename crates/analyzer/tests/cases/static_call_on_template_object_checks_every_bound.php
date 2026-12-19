<?php

declare(strict_types=1);

final class TemplateBoundInts
{
    public static function onlyHere(): int
    {
        return 1;
    }

    public static function create(): static
    {
        return new static();
    }
}

final class TemplateBoundNullableInts
{
    public static function create(): static
    {
        return new static();
    }
}

/**
 * @template T of TemplateBoundInts|TemplateBoundNullableInts
 *
 * @param T $object
 */
function static_call_on_template_object_checks_every_bound(object $object): int
{
    return $object::onlyHere(); // @mago-expect analysis:non-existent-method
}

/**
 * @template T of TemplateBoundInts|TemplateBoundNullableInts
 *
 * @param T $object
 *
 * @return T
 */
function static_factory_on_template_object_returns_the_template(object $object): object
{
    return $object::create();
}
