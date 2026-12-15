<?php

declare(strict_types=1);

interface MethodTagMeta {}

interface MethodTagOrmMeta extends MethodTagMeta {}

interface MethodTagManager
{
    public function get(string $className, int $depth = 0): MethodTagMeta;
}

/**
 * @method MethodTagOrmMeta get(string $className)
 */
interface MethodTagOrmManager extends MethodTagManager {}

function method_tag_remaining_parameters(MethodTagOrmManager $manager): MethodTagOrmMeta
{
    $manager->get('hello', 1);
    $manager->get(className: 'hello', depth: 2);

    // @mago-expect analysis:invalid-argument
    $manager->get('hello', 'deep');

    return $manager->get('hello');
}
