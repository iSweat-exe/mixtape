import { useLibrary } from "../state/library";
import { Avatar, AvatarStack } from "../ui/Cover";

interface Person {
  user: string;
  name: string;
}

/** Someone the playlists are shared with: the photo they sent, otherwise their initial. */
export function PersonAvatar({
  person,
  ...rest
}: { person: Person } & Pick<Parameters<typeof Avatar>[0], "online" | "size">) {
  const { photos } = useLibrary();
  return <Avatar name={person.name} image={photos[person.user] ?? null} {...rest} />;
}

export function PeopleStack({ people, size = "s" }: { people: Person[]; size?: "s" | "l" }) {
  const { photos } = useLibrary();
  const faces = people.map(({ user, name }) => ({ user, name, image: photos[user] }));
  return <AvatarStack people={faces} size={size} />;
}
