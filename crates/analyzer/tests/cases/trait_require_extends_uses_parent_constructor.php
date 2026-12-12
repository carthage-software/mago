<?php

declare(strict_types=1);

abstract class RequiredConstructorBase
{
    final public function __construct(
        public int $id,
    ) {}
}

/**
 * @require-extends RequiredConstructorBase
 */
trait MakesFromRequiredParent
{
    public static function make(int $id): static
    {
        return new static($id);
    }

    public static function makeInvalid(): static
    {
        // @mago-expect analysis:invalid-argument
        return new static('id');
    }
}

final class RequiredConstructorUser extends RequiredConstructorBase
{
    use MakesFromRequiredParent;
}
