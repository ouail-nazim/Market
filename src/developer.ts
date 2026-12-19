// The software's developer, shown in Administration › Développeur and used as the licence contact when the
// shop has not entered one. Compiled into the app: a shop cannot change it.
export const DEVELOPER = {
  name: "Ouail Nazim",
  phones: ["0540037061", "0540009237"],
  email: "",
};

export const developerContact = () => [...DEVELOPER.phones, DEVELOPER.email].filter(Boolean).join(" · ");
