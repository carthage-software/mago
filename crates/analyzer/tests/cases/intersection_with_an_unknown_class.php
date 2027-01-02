<?php

declare(strict_types=1);

/** @mago-expect analysis:non-existent-class-like */
function unknown_class_first(UnknownClassOfAnIntersection&Throwable $error): string
{
    return $error->getMessage();
}

/** @mago-expect analysis:non-existent-class-like */
function unknown_class_second(Throwable&UnknownClassOfAnIntersection $error): string
{
    return $error->getMessage();
}
