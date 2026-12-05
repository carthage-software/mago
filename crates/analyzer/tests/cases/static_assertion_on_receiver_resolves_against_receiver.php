<?php

declare(strict_types=1);

/**
 * @template-covariant N of null = never
 *
 * @mago-expect analysis:unused-template-parameter
 */
abstract class ReceiverModel
{
    public function __get(string $name): mixed
    {
        return null;
    }

    /** @psalm-assert-if-true static<never> $this */
    public function save(): bool
    {
        return true;
    }
}

/**
 * @template-covariant N of null = never
 *
 * @extends ReceiverModel<N>
 *
 * @property string|N $firstname
 */
final class ReceiverUser extends ReceiverModel
{
    public function savedName(): ?string
    {
        if ($this->save()) {
            return $this->firstname;
        }

        return null;
    }
}

/**
 * @template-covariant N of null = never
 *
 * @extends ReceiverModel<N>
 *
 * @property string|N $firstname
 */
class ReceiverOpenUser extends ReceiverModel
{
    /** @param ReceiverOpenUser<null> $other */
    public function savedOrSelf(ReceiverOpenUser $other): static
    {
        if ($other->save()) {
            // @mago-expect analysis:less-specific-return-statement
            return $other;
        }

        return $this;
    }
}

/**
 * @param ReceiverUser<null> $user
 *
 * @return ReceiverUser<never>|null
 */
function receiver_saved_user(ReceiverUser $user): ?ReceiverUser
{
    if ($user->save()) {
        return $user;
    }

    return null;
}

/** @param ReceiverUser<null> $user */
function receiver_saved_user_name(ReceiverUser $user): string
{
    if ($user->save()) {
        return $user->firstname;
    }

    return '';
}

/**
 * @param ReceiverOpenUser<null> $user
 *
 * @return ReceiverOpenUser<never>|null
 */
function receiver_saved_open_user(ReceiverOpenUser $user): ?ReceiverOpenUser
{
    if ($user->save()) {
        return $user;
    }

    return null;
}
