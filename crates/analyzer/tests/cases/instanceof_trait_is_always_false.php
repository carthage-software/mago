<?php

declare(strict_types=1);

trait InstanceofTraitMarker
{
}

class InstanceofTraitUser
{
    use InstanceofTraitMarker;
}

final class InstanceofTraitOther
{
}

function instanceof_trait_user(InstanceofTraitUser $user): void
{
    // @mago-expect analysis:impossible-condition
    if ($user instanceof InstanceofTraitMarker) {
        echo 'never';
    }
}

function instanceof_trait_other(InstanceofTraitOther $other): void
{
    // @mago-expect analysis:impossible-condition
    if ($other instanceof InstanceofTraitMarker) {
        echo 'never';
    }
}
