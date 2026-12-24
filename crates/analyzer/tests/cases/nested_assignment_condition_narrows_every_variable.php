<?php

final class User
{
    public string $name = '';
}

function find(): ?User
{
    return rand(0, 1) ? new User() : null;
}

function chain(?User $user, bool $online): void
{
    if ($current = ($previous = $user)) {
        echo $current->name;
        echo $previous->name;
    } elseif (($user = find()) !== null && $online) {
        echo $user->name;
    }
}
