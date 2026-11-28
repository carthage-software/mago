<?php

declare(strict_types=1);

final class ReflectionLazyGhostSubject {}

/** @throws ReflectionException */
function reflection_lazy_ghost(): ReflectionLazyGhostSubject
{
    $class = new ReflectionClass(ReflectionLazyGhostSubject::class);

    return $class->newLazyGhost(function (ReflectionLazyGhostSubject $subject): void {});
}

/** @return list<ReflectionAttribute<object>> */
function reflection_attributes(ReflectionLazyGhostSubject $subject): array
{
    return (new ReflectionObject($subject))->getAttributes();
}
