<?php

declare(strict_types=1);

class RequiredTagBase {}

/**
 * @phpstan-require-extends RequiredTagBase
 */
interface RequiresTagBase {}

interface InheritsTagBaseRequirement extends RequiresTagBase {}

final class ExtendsTagBase extends RequiredTagBase implements InheritsTagBaseRequirement {}

class ParentExtendsTagBase extends RequiredTagBase implements RequiresTagBase {}

final class ChildOfTagBaseImplementor extends ParentExtendsTagBase {}

// @mago-expect analysis:missing-required-parent
final class MissingTagBase implements RequiresTagBase {}

// @mago-expect analysis:missing-required-parent
final class MissingTagBaseThroughSubInterface implements InheritsTagBaseRequirement, RequiresTagBase {}

// @mago-expect analysis:missing-required-parent
abstract class AbstractMissingTagBase implements RequiresTagBase {}

// @mago-expect analysis:missing-required-parent
enum EnumMissingTagBase implements RequiresTagBase {}
