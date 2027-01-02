<?php

declare(strict_types=1);

abstract class DiscardBase
{
    #[\NoDiscard]
    abstract public static function make(): int;

    #[\NoDiscard]
    public static function build(): int
    {
        return 1;
    }

    public static function free(): int
    {
        return 1;
    }

    public static function create(): void
    {
        static::make(); // @mago-expect analysis:unused-method-call
        self::build(); // @mago-expect analysis:unused-method-call
        self::free();
        $kept = self::build();
        echo $kept;
    }
}

final class DiscardChild extends DiscardBase
{
    public static function make(): int
    {
        return 1;
    }

    public static function create(): void
    {
        self::make();
        parent::build(); // @mago-expect analysis:unused-method-call
        static::build(); // @mago-expect analysis:unused-method-call
    }

    #[\NoDiscard]
    public function value(): int
    {
        return 1;
    }
}

function discard_inherited(DiscardChild $child): void
{
    DiscardChild::build(); // @mago-expect analysis:unused-method-call
    DiscardChild::make();
    $child->value(); // @mago-expect analysis:unused-method-call
}
