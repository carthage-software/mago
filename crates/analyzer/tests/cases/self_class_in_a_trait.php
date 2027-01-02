<?php

declare(strict_types=1);

abstract class SelfClassInATraitBase
{
    public static function make(): int
    {
        return 1;
    }
}

class SelfClassInATraitMiddle extends SelfClassInATraitBase {}

/** @require-extends SelfClassInATraitBase */
trait SelfClassInATrait
{
    public function isUser(): bool
    {
        return self::class === SelfClassInATraitUser::class;
    }

    public function extendsMiddle(): bool
    {
        return parent::class === SelfClassInATraitMiddle::class;
    }

    /** @mago-expect analysis:redundant-comparison */
    public function isStranger(): bool
    {
        return self::class === SelfClassInATraitStranger::class;
    }

    public function calls(): int
    {
        $self = self::class;
        $parent = parent::class;

        return $self::make() + $parent::make();
    }
}

class SelfClassInATraitUser extends SelfClassInATraitMiddle
{
    use SelfClassInATrait;
}

final class SelfClassInATraitStranger {}
