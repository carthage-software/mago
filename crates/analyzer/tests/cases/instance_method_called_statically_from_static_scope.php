<?php

declare(strict_types=1);

class StaticScopeInstanceBase
{
    public function value(): int
    {
        return 1;
    }
}

final class StaticScopeInstanceChild extends StaticScopeInstanceBase
{
    public static function throughSelf(): int
    {
        // @mago-expect analysis:invalid-static-method-access,mixed-return-statement
        return self::value();
    }

    public static function throughParentCallable(): Closure
    {
        // @mago-expect analysis:invalid-static-method-access,never-return
        return parent::value(...);
    }

    public static function throughName(): int
    {
        // @mago-expect analysis:invalid-static-method-access,mixed-return-statement
        return StaticScopeInstanceChild::value();
    }

    public function fromInstance(): int
    {
        return self::value() + parent::value();
    }

    public function callableFromInstance(): Closure
    {
        return parent::value(...);
    }
}
