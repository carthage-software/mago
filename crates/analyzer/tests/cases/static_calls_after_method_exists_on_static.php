<?php

declare(strict_types=1);

abstract class LateStaticGuardBase
{
    public function viaThis(): mixed
    {
        if (!method_exists($this, 'fromThis')) {
            return null;
        }

        return [static::fromThis(), [static::class, 'fromThis'](), call_user_func([static::class, 'fromThis'])];
    }

    public function viaStaticClass(): mixed
    {
        if (!method_exists(static::class, 'fromStatic')) {
            return null;
        }

        return [
            static::fromStatic(),
            $this->fromStatic(),
            [static::class, 'fromStatic'](),
            call_user_func([static::class, 'fromStatic']),
            call_user_func([$this, 'fromStatic']),
        ];
    }

    public static function viaCalledClass(): mixed
    {
        if (!method_exists(get_called_class(), 'fromCalledClass')) {
            return null;
        }

        return [static::fromCalledClass(), call_user_func([static::class, 'fromCalledClass'])];
    }

    public function viaSelf(): mixed
    {
        if (!method_exists(self::class, 'fromSelf')) {
            return null;
        }

        // @mago-expect analysis:non-existent-method
        return static::fromSelf();
    }

    public function viaOther(LateStaticGuardBase $other): mixed
    {
        if (!method_exists($other, 'fromOther')) {
            return null;
        }

        // @mago-expect analysis:non-existent-method
        return static::fromOther();
    }

    public function otherBranch(): mixed
    {
        if (method_exists($this, 'fromOtherBranch')) {
            return null;
        }

        // @mago-expect analysis:non-existent-method
        return static::fromOtherBranch();
    }
}

final class LateStaticGuardChild extends LateStaticGuardBase
{
    protected static function fromThis(): string
    {
        return 'this';
    }

    protected static function fromStatic(): string
    {
        return 'static';
    }

    protected static function fromCalledClass(): string
    {
        return 'called class';
    }

    // @mago-expect analysis:unused-method
    protected static function fromSelf(): string
    {
        return 'self';
    }

    // @mago-expect analysis:unused-method
    protected static function fromOther(): string
    {
        return 'other';
    }

    // @mago-expect analysis:unused-method
    protected static function fromOtherBranch(): string
    {
        return 'other branch';
    }
}
