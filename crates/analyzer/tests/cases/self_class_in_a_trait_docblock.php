<?php

declare(strict_types=1);

abstract class SelfClassDocblockBase {}

/** @require-extends SelfClassDocblockBase */
trait SelfClassDocblock
{
    /** @var self::class */
    public string $owner = self::class;

    /** @var parent::class|null */
    public ?string $parent = null;

    /** @return self::class */
    public static function of(): string
    {
        return self::class;
    }

    /** @return parent::class */
    public function up(): string
    {
        return parent::class;
    }

    /** @param self::class $name */
    public function take(string $name): string
    {
        return $name;
    }
}

final class SelfClassDocblockUser extends SelfClassDocblockBase
{
    use SelfClassDocblock;
}

function read_self_class_docblocks(SelfClassDocblockUser $user): string
{
    $user->owner = SelfClassDocblockUser::class;
    $user->parent = SelfClassDocblockBase::class;
    \Mago\confirm(SelfClassDocblockUser::of(), "class-string('SelfClassDocblockUser')");
    \Mago\confirm($user->up(), "class-string('SelfClassDocblockBase')");

    return $user->take(SelfClassDocblockUser::class);
}

function take_another_class(SelfClassDocblockUser $user): string
{
    // @mago-expect analysis:invalid-argument
    return $user->take(SelfClassDocblockBase::class);
}
